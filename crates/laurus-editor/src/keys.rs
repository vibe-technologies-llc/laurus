use egui::{
    Align, ComboBox, Context, DragValue, FontId, Id, Label, Layout, RichText, ScrollArea, Shape,
    Ui, epaint::RectShape, vec2,
};
use laurus_input::{Acts, Made, Making, Reads};
use laurus_platform::{Caps, Event};
use laurus_runtime::{
    Binding, Source, making_of,
    settings::{Change, Listening, capitalized, title_of, title_of_an_action},
};
use laurus_scene::Project;

use crate::{glyph::Icon, lettering::Lettering, look};

const SHARE_OF_A_LABEL: f32 = 0.32;
const WIDEST_LABEL: f32 = 180.0;
const MOST_TIMES: f32 = 100.0;
const LOWEST: f32 = 120.0;
const HIGHEST: f32 = 340.0;
const TIMES: f32 = 72.0;
const WIDEST_WAY_OF_ACTING: f32 = 124.0;
const WAYS_OF_ACTING: [(&str, Acts); 4] = [
    ("Never", Acts::Never),
    ("Always", Acts::Always),
    ("While held", Acts::WhileHeld),
    ("While not held", Acts::WhileNotHeld),
];
pub const ADDS_A_BINDING: &str = "Add binding";
pub const REMOVES_A_BINDING: &str = "Remove binding";
pub const TAKES_OUT_OF_THE_PROJECT: &str = "Take out of the project";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Button,
    Between,
    Way,
    Push,
    Wheel,
    Turn,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfTheProject {
    pub project: Project,
    pub lettering: Lettering,
    listening: Option<Listening>,
    action: String,
    sort: Sort,
}

pub enum Rowed {
    Listens(usize),
    Becomes(Vec<Source>),
    Resets,
}

enum Asks {
    Listens(Listening),
    Says(Made, Reads),
    Leaves(String, String),
    Adds,
}

impl Sort {
    const ALL: [Self; 6] = [
        Self::Button,
        Self::Between,
        Self::Way,
        Self::Push,
        Self::Wheel,
        Self::Turn,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Button => "Button",
            Self::Between => "Less and more",
            Self::Way => "Four ways",
            Self::Push => "Pointer",
            Self::Wheel => "Wheel",
            Self::Turn => "Pad motion",
        }
    }

    fn reads(self) -> Reads {
        let none = || Vec::<Source>::new();

        match self {
            Self::Button => Reads::button(none()),
            Self::Between => Reads::between(none(), none()),
            Self::Way => Reads::way(none(), none(), none(), none()),
            Self::Push => Reads::Push { times: 1.0 },
            Self::Wheel => Reads::wheel(1.0),
            Self::Turn => Reads::turn(1.0),
        }
    }
}

pub fn keys_are_capped(context: &Context, caps: &Caps) {
    context.data_mut(|data| data.insert_temp(Id::NULL, caps.clone()));
}

fn cap_of(context: &Context, source: Source) -> Option<String> {
    let Source::Key(key) = source else {
        return None;
    };
    let cap = context
        .data(|data| data.get_temp::<Caps>(Id::NULL))?
        .on(key)?;
    let is_written = context.fonts_mut(|fonts| fonts.has_glyph(&FontId::default(), cap));

    is_written.then(|| cap.to_string())
}

fn called(context: &Context, source: Source) -> String {
    let names: Vec<String> = source
        .parts()
        .map(|part| cap_of(context, part).unwrap_or_else(|| part.label()))
        .collect();

    names.join(" + ")
}

pub fn named_context(context: &str) -> String {
    capitalized(&context.replace('-', " "))
}

pub fn group(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .small()
            .family(look::medium())
            .color(look::QUIET),
    );
}

pub fn room_of_a_label(ui: &Ui) -> f32 {
    (ui.available_width() * SHARE_OF_A_LABEL).min(WIDEST_LABEL)
}

pub fn label(ui: &mut Ui, said: &str, asked_as: &str, is_changed: bool) {
    let width = room_of_a_label(ui);
    let said_as = if is_changed {
        RichText::new(said).family(look::medium()).color(look::TEXT)
    } else {
        RichText::new(said).color(look::QUIET)
    };

    ui.allocate_ui_with_layout(
        vec2(width, look::ROW),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(Label::new(said_as).truncate())
                .on_hover_text(asked_as);
        },
    );
}

pub fn row(
    ui: &mut Ui,
    binding: &Binding,
    is_changed: bool,
    resets: Option<&str>,
) -> Option<Rowed> {
    let mut asked = None;

    label(ui, &title_of(binding), &binding.label(), is_changed);

    for (slot, source) in binding.sources.iter().enumerate() {
        let mut said = RichText::new(called(ui.ctx(), *source));

        if binding.conflicts.contains(source) {
            said = said.color(look::WARNING);
        }

        let behind = ui.painter().add(Shape::Noop);
        let replaces = look::flat(ui, |ui| ui.button(said)).on_hover_text("Replace binding");

        if replaces.clicked() {
            asked = Some(Rowed::Listens(slot));
        }

        ui.add_space(-look::GAP);

        let removes = look::icon_button(ui, Icon::Close, REMOVES_A_BINDING);
        let one = replaces.rect.union(removes.rect);

        if replaces.rect.center().y == removes.rect.center().y {
            ui.painter()
                .set(behind, RectShape::filled(one, look::ROUND, look::RAISED));
        }

        if removes.on_hover_text(REMOVES_A_BINDING).clicked() {
            let mut sources = binding.sources.clone();

            sources.remove(slot);
            asked = Some(Rowed::Becomes(sources));
        }
    }

    if look::icon_button(ui, Icon::Add, ADDS_A_BINDING).clicked() {
        asked = Some(Rowed::Listens(binding.sources.len()));
    }

    if let Some(hint) = resets
        && gives_up(ui, "Reset", hint)
    {
        asked = Some(Rowed::Resets);
    }

    asked
}

fn gives_up(ui: &mut Ui, said: &str, hint: &str) -> bool {
    look::flat(ui, |ui| {
        ui.button(RichText::new(said).color(look::QUIET))
            .on_hover_text(hint)
            .clicked()
    })
}

pub fn asks_for_a_key(ui: &mut Ui, listening: &Listening) {
    let title = title_of(&listening.binding);
    let (asks, how) = listening.held().map_or_else(
        || {
            (
                format!("{title}: press a key or a button"),
                "Or hold one and press another. Esc cancels.",
            )
        },
        |held| {
            (
                format!("{title}: {} + …", called(ui.ctx(), held)),
                "Or let go for it alone. Esc cancels.",
            )
        },
    );
    let how = RichText::new(how).small().color(look::QUIET);

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::TIGHT;
        ui.spacing_mut().interact_size.y = 0.0;

        ui.colored_label(look::ACCENT, asks);
        ui.label(how);
    });
}

fn times(ui: &mut Ui, reads: &Reads) -> Option<Reads> {
    let (said, mut times) = match reads {
        Reads::Push { times } => ("Pointer", *times),
        Reads::Wheel { times, .. } => ("Wheel", *times),
        Reads::Turn { times, .. } => ("Pad motion", *times),
        _ => return None,
    };

    ui.label(RichText::new(said).color(look::QUIET));

    look::number(
        ui,
        TIMES,
        DragValue::new(&mut times)
            .range(-MOST_TIMES..=MOST_TIMES)
            .speed(0.01)
            .max_decimals(3)
            .suffix(RichText::new("×").color(look::DIM)),
    )
    .accessible_name(format!("How much of the {} is heard", said.to_lowercase()))
    .on_hover_text("How much of each move is heard; below nothing it is turned round")
    .changed()
    .then(|| match reads {
        Reads::Wheel { less, more, .. } => Reads::Wheel {
            times,
            less: less.clone(),
            more: more.clone(),
        },
        Reads::Turn { acts, held, .. } => Reads::Turn {
            times,
            acts: *acts,
            held: held.clone(),
        },
        _ => Reads::Push { times },
    })
}

fn when_it_acts(ui: &mut Ui, reads: &Reads) -> Option<Reads> {
    let Reads::Turn { times, acts, held } = reads else {
        return None;
    };
    let mut chosen = *acts;
    let said = WAYS_OF_ACTING
        .iter()
        .find(|(_, one)| one == acts)
        .map_or("", |(said, _)| *said);

    ui.name_inputs("When the pad's motion is heard", |ui| {
        ComboBox::from_id_salt("acts")
            .icon(look::chevron)
            .selected_text(said)
            .width(WIDEST_WAY_OF_ACTING)
            .show_ui(ui, |ui| {
                for (said, acts) in WAYS_OF_ACTING {
                    look::choice(ui, &mut chosen, acts, said);
                }
            });
    });

    (chosen != *acts).then(|| Reads::Turn {
        times: *times,
        acts: chosen,
        held: held.clone(),
    })
}

impl OfTheProject {
    pub fn of(project: Project, lettering: Lettering) -> Self {
        Self {
            project,
            lettering,
            listening: None,
            action: String::new(),
            sort: Sort::default(),
        }
    }

    pub const fn listening(&self) -> Option<&Listening> {
        self.listening.as_ref()
    }

    pub fn hears(&mut self, events: &[Event]) {
        let Some(heard) = self
            .listening
            .as_mut()
            .and_then(|listening| listening.heard(events))
        else {
            return;
        };

        self.listening = None;

        if let Some(Change::Bind(binding, Some(sources))) = heard {
            let making = making_of(&self.project);
            let made = making.made_of(&self.project.bindings).actions;

            let asked = made
                .iter()
                .find(|made| made.context == binding.context && made.action == binding.action);

            if let Some(made) = asked {
                let reads = made.reads.with_side(binding.side, &sources);

                making.says(
                    &mut self.project.bindings,
                    made.context,
                    made.action.as_ref(),
                    &reads,
                );
            }
        }
    }

    pub fn keys(&mut self, ui: &mut Ui) {
        let making = making_of(&self.project);
        let made = making.made_of(&self.project.bindings);
        let mut asked = None;

        let taken = look::DIALOG + Lettering::height(&self.project);
        let height = (ui.ctx().content_rect().height() - taken).clamp(LOWEST, HIGHEST);

        ui.label(look::title("Keys"));
        ui.label(
            RichText::new("Bold actions are set by this project. Orange marks a conflict.")
                .small()
                .color(look::QUIET),
        );

        ScrollArea::vertical()
            .id_salt("keys")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (context, action) in &made.bound_to_nothing {
                    asked = bound_to_nothing(ui, context, action).or(asked.take());
                }

                let (scripted, engines): (Vec<_>, Vec<_>) = made
                    .actions
                    .iter()
                    .partition(|one| one.context == making.adds_to());

                ui.add_space(look::SMALL);
                group(ui, "Asked for by scripts");

                for one in scripted {
                    asked = action(ui, one).or(asked.take());
                }

                if self.adds(ui, &making) {
                    asked = Some(Asks::Adds);
                }

                let mut context = "";

                for one in engines {
                    if one.context != context {
                        context = one.context;
                        ui.add_space(look::SPACE);
                        group(ui, &named_context(context));
                    }

                    asked = action(ui, one).or(asked.take());
                }
            });

        self.does(asked, &making);
    }

    fn does(&mut self, asked: Option<Asks>, making: &Making) {
        let bindings = &mut self.project.bindings;

        match asked {
            None => {}
            Some(Asks::Listens(listening)) => self.listening = Some(listening),
            Some(Asks::Leaves(context, action)) => Making::leaves(bindings, &context, &action),

            Some(Asks::Says(made, reads)) => {
                making.says(bindings, made.context, made.action.as_ref(), &reads);
            }

            Some(Asks::Adds) => {
                making.adds(bindings, &self.action, &self.sort.reads());
                self.action.clear();
            }
        }
    }

    fn adds(&mut self, ui: &mut Ui, making: &Making) -> bool {
        let is_free = making.may_add(&self.project.bindings, &self.action);

        let adds = ui
            .horizontal(|ui| {
                ui.add(
                    look::field(&mut self.action)
                        .hint_text("New action")
                        .desired_width(WIDEST_LABEL),
                );
                ui.name_inputs("Kind of action", |ui| {
                    ComboBox::from_id_salt("sort")
                        .icon(look::chevron)
                        .selected_text(self.sort.name())
                        .width(WIDEST_LABEL * 0.75)
                        .show_ui(ui, |ui| {
                            for sort in Sort::ALL {
                                look::choice(ui, &mut self.sort, sort, sort.name());
                            }
                        });
                });

                ui.add_enabled(is_free, egui::Button::new("Add")).clicked()
            })
            .inner;

        if !is_free && !self.action.is_empty() {
            ui.label(
                RichText::new("Small letters, digits and dashes, and none that is there already")
                    .small()
                    .color(look::WRONG),
            );
        }

        adds
    }
}

fn bound_to_nothing(ui: &mut Ui, context: &str, action: &str) -> Option<Asks> {
    ui.horizontal(|ui| {
        let removes = look::icon_button(ui, Icon::Remove, TAKES_OUT_OF_THE_PROJECT).clicked();
        let said = format!("{context} {action}");

        ui.add(
            Label::new(
                RichText::new(format!(
                    "{} is written as nothing that is asked for. Until it is gone, no key of the project is heard.",
                    said.trim_end()
                ))
                .color(look::WARNING),
            )
            .wrap(),
        );

        removes.then(|| Asks::Leaves(context.to_owned(), action.to_owned()))
    })
    .inner
}

fn action(ui: &mut Ui, made: &Made) -> Option<Asks> {
    let leaves = || Asks::Leaves(made.context.to_owned(), made.action.to_string());
    let hint = made.is_said.then_some(if made.is_its_own {
        "Take the action out of the project"
    } else {
        "Leave it to the engine"
    });
    let bindings = made.bindings();
    let mut asked = None;

    ui.push_id((made.context, made.action.as_ref()), |ui| {
        if bindings.is_empty() || matches!(made.reads, Reads::Wheel { .. } | Reads::Turn { .. }) {
            ui.horizontal_wrapped(|ui| {
                let title = title_of_an_action(made.context, &made.action);

                label(ui, &title, &made.action, made.is_said);

                if let Some(reads) = times(ui, &made.reads) {
                    asked = Some(Asks::Says(made.clone(), reads));
                }

                if let Some(reads) = when_it_acts(ui, &made.reads) {
                    asked = Some(Asks::Says(made.clone(), reads));
                }

                if bindings.is_empty()
                    && let Some(hint) = hint
                    && gives_up(ui, given_up(made), hint)
                {
                    asked = Some(leaves());
                }
            });
        }

        for (at, binding) in bindings.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let rowed = row(ui, binding, made.is_said, None);

                asked = match rowed {
                    Some(Rowed::Listens(slot)) => {
                        Some(Asks::Listens(Listening::to(binding.clone(), slot)))
                    }

                    Some(Rowed::Becomes(sources)) => Some(Asks::Says(
                        made.clone(),
                        made.reads.with_side(binding.side, &sources),
                    )),

                    Some(Rowed::Resets) | None => asked.take(),
                };

                if at == 0
                    && let Some(hint) = hint
                    && gives_up(ui, given_up(made), hint)
                {
                    asked = Some(leaves());
                }
            });
        }
    });

    asked
}

const fn given_up(made: &Made) -> &'static str {
    if made.is_its_own { "Remove" } else { "Reset" }
}
