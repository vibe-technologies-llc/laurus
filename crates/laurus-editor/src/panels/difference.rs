use std::collections::{BTreeMap, BTreeSet};

use egui::{Align, Label, Layout, Rect, RichText, Role, ScrollArea, Sense, Ui, pos2, vec2};
use laurus_color::ImageDescription;
use laurus_scene::{Became, Delta, EntityDifference, Id, Over, Registry, Stand};
use toml::{Table, Value};

use self::words::{Said, Words};
use crate::{
    aloud::{self, End, Laid, Shown, Thing},
    colour::Shades,
    document::Document,
    glyph::Icon,
    log::with_its_causes,
    look::{self, Marked, ROW},
    panels::tree::glyph_of,
    versions::{AsScene, Of, Scenes},
};

mod words;

pub const AS_A_SCENE: &str = "As a scene";
pub const AS_TEXT: &str = "As text";
pub const NAMED: &str = "What changed in the scene";
pub const ONLY_WRITTEN_OTHERWISE: &str = "Nothing of the scene differs, only how it is written";
const OF_THE_SCENE: &str = "The scene";
const MOST_ENTITIES_SHOWN: usize = 500;
const MOST_ROWS_SHOWN_OF_ONE: usize = 40;
const MOST_ROWS_UNFOLDED_UNASKED: usize = 6;
const SHARE_OF_THE_LABELS: f32 = 0.36;
const WIDEST_LABELS: f32 = 300.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Seen {
    #[default]
    Scene,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
enum Is {
    Band,
    Entity {
        name: String,
        icon: Icon,
        became: Became,
        changes: usize,
        is_folded: bool,
    },
    Field {
        label: String,
        says: Option<&'static str>,
        before: Said,
        after: Said,
    },
    LeftOut(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    of: Option<Id>,
    is: Is,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MadeOf {
    of: Of,
    times_diffed: u64,
    document: Option<(u64, u64)>,
    times_folded: u64,
}

#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub document: Option<&'a Document>,
    pub is_open: bool,
    pub display: &'a ImageDescription,
}

#[derive(Default)]
pub struct Differences {
    seen: Seen,
    flipped: BTreeSet<Id>,
    times_folded: u64,
    rows: Vec<Row>,
    made_of: Option<MadeOf>,
    stands_on: Option<usize>,
    is_pressed: bool,
}

const fn said_of(became: Became) -> &'static str {
    match became {
        Became::Added => "added",
        Became::Removed => "removed",
        Became::Changed => "changed",
    }
}

const fn tone_of(became: Became) -> egui::Color32 {
    match became {
        Became::Added => look::SUCCESS,
        Became::Removed => look::WRONG,
        Became::Changed => look::WARNING,
    }
}

fn counted(entities: &[EntityDifference]) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();

    for entity in entities {
        *counts.entry(said_of(entity.became)).or_default() += 1;
    }

    let said: Vec<String> = [Became::Added, Became::Removed, Became::Changed]
        .map(said_of)
        .into_iter()
        .filter_map(|became| Some(format!("{} {became}", counts.get(became)?)))
        .collect();

    said.join(", ")
}

fn rows_of_a_part(words: &Words, part: &str, delta: &Delta, is_inside: bool) -> Vec<Is> {
    let table_of = |stand: &Stand| match stand {
        Stand::Said(Value::Table(table)) => Some(table.clone()),
        _ => None,
    };
    let tables = [table_of(&delta.before), table_of(&delta.after)];

    let fields: BTreeSet<&String> = tables.iter().flatten().flat_map(Table::keys).collect();

    let side = |stand: &Stand, table: Option<&Table>, field: &str| match table {
        Some(table) => table.get(field).map_or_else(
            || words.unsaid_field(part, field, is_inside),
            |value| words.of_a_field(part, field, value),
        ),

        None => Words::of_a_part_not_said(stand, is_inside),
    };

    let rows: Vec<Is> = fields
        .into_iter()
        .filter(|field| match &tables {
            [Some(before), Some(after)] => before.get(*field) != after.get(*field),
            _ => true,
        })
        .map(|field| Is::Field {
            label: words.label_of(part, field),
            says: words.says(part, Some(field)),
            before: side(&delta.before, tables[0].as_ref(), field),
            after: side(&delta.after, tables[1].as_ref(), field),
        })
        .collect();

    if !rows.is_empty() {
        return rows;
    }

    let whole = |stand: &Stand, table: &Option<Table>| match table {
        Some(_) => Said::of("There".to_owned()),
        None => Words::of_a_part_not_said(stand, is_inside),
    };

    vec![Is::Field {
        label: words.label(&delta.over),
        says: words.says(part, None),
        before: whole(&delta.before, &tables[0]),
        after: whole(&delta.after, &tables[1]),
    }]
}

fn rows_of(words: &Words, delta: &Delta, is_inside: bool) -> Vec<Is> {
    match &delta.over {
        Over::Part(part) => rows_of_a_part(words, part, delta, is_inside),

        Over::Field { part, field } => {
            let side = |stand: &Stand| match stand {
                Stand::Said(value) => words.of_a_field(part, field, value),
                Stand::Unsaid | Stand::TakenAway => words.unsaid_field(part, field, is_inside),
            };

            vec![Is::Field {
                label: words.label(&delta.over),
                says: words.says(part, Some(field)),
                before: side(&delta.before),
                after: side(&delta.after),
            }]
        }

        Over::Entity | Over::Ring | Over::Name | Over::Parent | Over::Order | Over::From => {
            vec![Is::Field {
                label: words.label(&delta.over),
                says: None,
                before: words.of_a_slot(&delta.over, &delta.before, is_inside),
                after: words.of_a_slot(&delta.over, &delta.after, is_inside),
            }]
        }
    }
}

fn left_out(of: Option<&Id>, count: usize, what: &str) -> Option<Row> {
    (count > 0).then(|| Row {
        of: of.cloned(),
        is: Is::LeftOut(format!("{count} more {what} not shown")),
    })
}

fn rows_of_the_scene(words: &Words, scenes: &Scenes) -> Vec<Row> {
    let difference = &scenes.difference;
    let called = |[once, now]: &[Id; 2], label: &str| Is::Field {
        label: label.to_owned(),
        says: None,
        before: Said::of(once.to_string()),
        after: Said::of(now.to_string()),
    };
    let of_the_parts = difference
        .whole
        .iter()
        .flat_map(|delta| rows_of(words, delta, false));

    let of_the_names = difference
        .called
        .iter()
        .map(|line| called(line, "Called anew"))
        .chain(
            difference
                .no_longer_called
                .iter()
                .map(|line| called(line, "No longer called anew")),
        );

    let mut rows: Vec<Is> = of_the_parts.chain(of_the_names).collect();

    if rows.is_empty() {
        return Vec::new();
    }

    let more = rows.len().saturating_sub(MOST_ROWS_SHOWN_OF_ONE);

    rows.truncate(MOST_ROWS_SHOWN_OF_ONE);

    [Is::Band]
        .into_iter()
        .chain(rows)
        .map(|is| Row { of: None, is })
        .chain(left_out(None, more, "changes"))
        .collect()
}

impl Row {
    fn told(&self) -> String {
        match &self.is {
            Is::Band => OF_THE_SCENE.to_owned(),
            Is::LeftOut(said) => said.clone(),

            Is::Entity {
                name,
                became,
                changes,
                is_folded,
                ..
            } => {
                let mut said = vec![name.clone()];

                if let Some(id) = &self.of
                    && id.as_str() != name
                {
                    said.push(id.to_string());
                }

                said.push(said_of(*became).to_owned());

                if *changes > 0 {
                    let folded = if *is_folded { "folded" } else { "unfolded" };
                    let counted = if *changes == 1 { "line" } else { "lines" };

                    said.push(format!("{changes} {counted} {folded}"));
                }

                said.join(", ")
            }

            Is::Field {
                label,
                before,
                after,
                ..
            } => format!("{label}, {} before, {} after", before.text, after.text),
        }
    }

    const fn role(&self) -> Role {
        match self.is {
            Is::Entity { .. } => Role::Button,
            Is::Band | Is::Field { .. } | Is::LeftOut(_) => Role::Label,
        }
    }
}

impl Differences {
    pub fn head<'a>(&mut self, ui: &mut Ui, as_scene: &'a AsScene) -> Option<&'a Scenes> {
        match as_scene {
            AsScene::Not => None,

            AsScene::OnlyText(why) => {
                let why = with_its_causes(why);

                look::head(ui, |ui| {
                    let said = format!("Shown as text: {why}");

                    ui.add(Label::new(RichText::new(&said).color(look::WARNING)).truncate())
                        .on_hover_text(&why);
                });
                look::rule(ui);

                None
            }

            AsScene::Told(scenes) => {
                look::head(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = look::TIGHT;

                    look::segments(ui, |ui| {
                        look::choice(ui, &mut self.seen, Seen::Scene, AS_A_SCENE).on_hover_text(
                            "What differs by entity, part and field, as the scene reads",
                        );
                        look::choice(ui, &mut self.seen, Seen::Text, AS_TEXT)
                            .on_hover_text("The lines of the file that differ");
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let said = counted(&scenes.difference.entities);

                        ui.add(Label::new(RichText::new(said).color(look::DIM)).truncate());
                    });
                });
                look::rule(ui);

                (self.seen == Seen::Scene).then_some(scenes)
            }
        }
    }

    fn follows(&mut self, made_of: MadeOf, scenes: &Scenes, around: Around) {
        if self.made_of.as_ref() == Some(&made_of) {
            return;
        }

        if self.made_of.as_ref().map(|made| &made.of) != Some(&made_of.of) {
            self.flipped.clear();
            self.stands_on = None;
        }

        let unopened;
        let registry = match around.document {
            Some(document) => document.registry(),

            None => {
                unopened = Registry::default();
                &unopened
            }
        };
        let open = around
            .document
            .filter(|_| around.is_open)
            .map(Document::scene);

        let words = Words {
            registry,
            scenes: [Some(&scenes.after), Some(&scenes.before), open],
        };
        let entities = &scenes.difference.entities;

        let mut rows = rows_of_the_scene(&words, scenes);

        for entity in entities.iter().take(MOST_ENTITIES_SHOWN) {
            let id = &entity.id;
            let is_inside = id.is_inside();

            let mut within: Vec<Is> = entity
                .deltas
                .iter()
                .flat_map(|delta| rows_of(&words, delta, is_inside))
                .collect();

            let changes = within.len();
            let is_folded = (changes > MOST_ROWS_UNFOLDED_UNASKED) != self.flipped.contains(id);
            let icon = words
                .written_of(id)
                .map(glyph_of)
                .find(|icon| *icon != Icon::Entity)
                .unwrap_or(Icon::Entity);

            rows.push(Row {
                of: Some(id.clone()),
                is: Is::Entity {
                    name: words.name_of(id),
                    icon,
                    became: entity.became,
                    changes,
                    is_folded,
                },
            });

            if is_folded {
                continue;
            }

            within.truncate(MOST_ROWS_SHOWN_OF_ONE);
            rows.extend(within.into_iter().map(|is| Row {
                of: Some(id.clone()),
                is,
            }));
            rows.extend(left_out(
                Some(id),
                changes.saturating_sub(MOST_ROWS_SHOWN_OF_ONE),
                "lines",
            ));
        }

        rows.extend(left_out(
            None,
            entities.len().saturating_sub(MOST_ENTITIES_SHOWN),
            "entities",
        ));

        self.stands_on = self.stands_on.filter(|at| *at < rows.len());
        self.rows = rows;
        self.made_of = Some(made_of);
    }

    fn flips(&mut self, ui: &Ui, id: Id) {
        if !self.flipped.remove(&id) {
            self.flipped.insert(id);
        }

        self.times_folded += 1;
        ui.ctx().request_repaint();
    }

    pub fn lists(
        &mut self,
        ui: &mut Ui,
        (of, times_diffed): (&Of, u64),
        scenes: &Scenes,
        around: Around,
    ) -> Option<Id> {
        let made_of = MadeOf {
            of: of.clone(),
            times_diffed,
            document: around
                .document
                .map(|document| (document.serial(), document.revision())),
            times_folded: self.times_folded,
        };

        self.follows(made_of, scenes, around);

        if self.rows.is_empty() {
            look::nothing(ui, Icon::Check, ONLY_WRITTEN_OTHERWISE, "");

            return None;
        }

        ui.spacing_mut().item_spacing.y = 0.0;

        let shades = Shades::on(around.display);
        let (over, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let rows = std::mem::take(&mut self.rows);

        let mut chosen = None;
        let mut flipped = None;

        let scrolled = ScrollArea::vertical()
            .id_salt(("as a scene", of_salt(of)))
            .auto_shrink(false)
            .show_rows(ui, ROW, rows.len(), |ui, seen| {
                let first = ui
                    .max_rect()
                    .translate(vec2(0.0, -(seen.start as f32) * ROW));
                let laid = Laid {
                    first: first.with_max_y(first.top() + ROW),
                    columns: 1,
                    across: 0.0,
                    down: ROW,
                };

                let (opened, folded) = self.steps(ui, &rows, (&laid, seen.start));

                chosen = opened;
                flipped = folded;

                for at in seen {
                    let row = &rows[at];
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                    let response =
                        ui.interact(rect, ui.make_persistent_id(("differs", at)), Sense::CLICK);
                    let marked = if self.stands_on == Some(at) {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    };

                    if row.is == Is::Band {
                        ui.painter().rect_filled(rect, 0.0, look::RAISED);
                    }

                    look::band(ui, &response, marked);
                    paints(ui, rect, row, shades.as_ref());

                    if response.clicked() {
                        self.stands_on = Some(at);
                        self.is_pressed = true;

                        let is_on_the_turn = response
                            .interact_pointer_pos()
                            .is_some_and(|at| turn_of(rect).x_range().contains(at.x));

                        match &row.is {
                            Is::Entity { .. } if is_on_the_turn => flipped = row.of.clone(),
                            _ => chosen = row.of.clone(),
                        }
                    }

                    response.on_hover_text(hint_of(row));
                }
            });

        self.rows = rows;

        let [_, before, after] = columns(over.with_max_x(scrolled.inner_rect.right()));

        look::name(ui, before, "Before", look::DIM);
        look::name(ui, after, "After", look::DIM);

        if let Some(id) = flipped {
            self.flips(ui, id);
        }

        chosen.filter(|_| around.is_open)
    }

    fn steps(
        &mut self,
        ui: &Ui,
        rows: &[Row],
        (laid, seen): (&Laid, usize),
    ) -> (Option<Id>, Option<Id>) {
        let within = ui.clip_rect();
        let stop = aloud::stop(ui, within, "differences", NAMED);

        if std::mem::take(&mut self.is_pressed) {
            aloud::is_pressed_into(&stop);
        }

        aloud::ring(ui, &stop, within);

        let told = aloud::things(
            ui,
            &stop,
            self.stands_on.as_ref(),
            aloud::about(rows.len(), self.stands_on, seen).map(|at| Thing {
                of: at,
                shown: Shown::At(laid.at(at).intersect(within)),
                is: rows[at].role(),
                name: rows[at].told(),
                is_chosen: self.stands_on == Some(at),
            }),
        );

        aloud::stands_at(ui, &stop, self.stands_on.map(|at| laid.at(at)));

        let pressed = aloud::pressed(ui, &stop);
        let by = pressed.goes.down + pressed.pages * laid.a_page(ui);

        let goes = match pressed.ends_at {
            Some(End::First) => aloud::after(rows.len(), Some(0), 0),
            Some(End::Last) => aloud::after(rows.len(), None, -1),
            None if by != 0 => aloud::after(rows.len(), self.stands_on, by),
            None => None,
        };

        if let Some(to) = told.or(goes) {
            self.stands_on = Some(to);
            ui.scroll_to_rect(laid.at(to), None);
        }

        let Some(row) = self.stands_on.and_then(|at| rows.get(at)) else {
            return (None, None);
        };

        let turns = match &row.is {
            Is::Entity {
                is_folded, changes, ..
            } if *changes > 0 => match pressed.goes.right {
                0 => false,
                right => *is_folded == (right > 0),
            },

            _ => false,
        };

        if pressed.goes.right < 0
            && !matches!(row.is, Is::Entity { .. })
            && row.of.is_some()
            && let Some(entity) = rows.iter().position(|other| other.of == row.of)
        {
            self.stands_on = Some(entity);
            ui.scroll_to_rect(laid.at(entity), None);
        }

        (
            row.of.clone().filter(|_| pressed.opens),
            row.of.clone().filter(|_| turns),
        )
    }
}

fn of_salt(of: &Of) -> (&str, bool) {
    match of {
        Of::Working(file) | Of::Conflicted(file) => (file, false),
        Of::InCommit(_, file) => (file, true),
    }
}

fn columns(row: Rect) -> [Rect; 3] {
    let label = (row.width() * SHARE_OF_THE_LABELS).min(WIDEST_LABELS);
    let begins = row.left() + label;
    let half = (row.right() - begins) * 0.5;

    let [before, after] = [0.0, half].map(|from| {
        row.with_min_x(begins + from)
            .with_max_x(begins + from + half - look::GAP)
    });

    [row.with_max_x(begins - look::GAP), before, after]
}

fn turn_of(row: Rect) -> Rect {
    Rect::from_min_size(
        pos2(row.left() + look::PAD, row.top()),
        vec2(look::INDENT, row.height()),
    )
}

fn hint_of(row: &Row) -> String {
    match &row.is {
        Is::Field {
            says: Some(says), ..
        } => format!("{}\n{says}", row.told()),

        _ => row.told(),
    }
}

fn paints_a_side(ui: &Ui, within: Rect, said: &Said, shades: Option<&Shades>) {
    let mut text = within;

    if let Some(held) = said.swatch
        && let Some(shades) = shades
    {
        let chip = Rect::from_center_size(
            within.left_center() + vec2(look::ICON * 0.5, 0.0),
            vec2(look::ICON, look::ICON),
        );

        ui.painter()
            .rect_filled(chip, look::TIGHT, shades.drawn(held));
        text.min.x = chip.right() + look::GAP;
    }

    let colour = if said.is_unsaid {
        look::DIM
    } else {
        look::TEXT
    };

    look::name(ui, text, &said.text, colour);
}

fn paints(ui: &Ui, rect: Rect, row: &Row, shades: Option<&Shades>) {
    let within = rect.shrink2(vec2(look::PAD, 0.0));

    match &row.is {
        Is::Band => {
            look::name(ui, within, OF_THE_SCENE, look::TEXT);
        }

        Is::LeftOut(said) => {
            let indented = within.with_min_x(within.left() + 2.0 * look::INDENT);

            look::name(ui, indented, said, look::DIM);
        }

        Is::Entity {
            name,
            icon,
            became,
            changes,
            is_folded,
        } => {
            let turn = turn_of(rect);
            let glyph = turn.center() + vec2(look::INDENT, 0.0);
            let word = within.with_min_x(within.right() - within.width() * 0.2);

            let called = within
                .with_min_x(glyph.x + look::ICON * 0.5 + look::GAP)
                .with_max_x(word.left() - look::GAP);

            if *changes > 0 {
                let opened = if *is_folded { Icon::Closed } else { Icon::Open };

                opened.paint(ui.painter(), turn.center(), look::QUIET);
            }

            icon.paint(ui.painter(), glyph, look::QUIET);

            let said = match &row.of {
                Some(id) if id.as_str() != name => format!("{name}  ·  {id}"),
                _ => name.clone(),
            };

            look::name(ui, called, &said, look::TEXT);
            look::name(ui, word, said_of(*became), tone_of(*became));
        }

        Is::Field {
            label,
            before,
            after,
            ..
        } => {
            let [named, was, is] = columns(within);

            look::name(
                ui,
                named.with_min_x(named.left() + 2.0 * look::INDENT),
                label,
                look::QUIET,
            );
            paints_a_side(ui, was, before, shades);
            paints_a_side(ui, is, after, shades);
        }
    }
}
