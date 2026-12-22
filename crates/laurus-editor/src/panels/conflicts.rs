use std::collections::{BTreeMap, BTreeSet};

use egui::{Align, Button, Label, Layout, Rect, RichText, ScrollArea, Sense, Ui, vec2};
use laurus_git::Id as CommitId;
use laurus_scene::{Alone, Conflict, Id, Merge, Over, Registry, Stand, Whose};
use toml::{Table, Value};

use crate::{
    bench::Ask,
    glyph::Icon,
    look::{self, ROW},
    versions::of,
};

const SHARE_OF_THE_LABELS: f32 = 0.3;
const NARROWEST_LABELS: f32 = 120.0;
const WIDEST_LABELS: f32 = 260.0;
const MOST_NAMED: usize = 3;
pub const SETTLES: &str = "Settle the scene";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Showing {
    #[default]
    Asked,
    Alone,
    Text,
}

#[derive(Default)]
pub struct Conflicts {
    pub showing: Showing,
    of: Option<CommitId>,
    answers: BTreeMap<String, Vec<Option<Whose>>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Entity(BTreeSet<usize>),
    Asked(usize),
    Told(usize),
}

struct Columns {
    label: Rect,
    sides: [Rect; 2],
}

#[derive(Clone, Copy)]
struct Told<'a> {
    entity: Option<&'a Id>,
    over: &'a Over,
    registry: &'a Registry,
}

pub const fn all_of(whose: Whose) -> &'static str {
    match whose {
        Whose::Ours => "All ours",
        Whose::Theirs => "All theirs",
    }
}

const fn side(whose: Whose) -> &'static str {
    match whose {
        Whose::Ours => "Ours",
        Whose::Theirs => "Theirs",
    }
}

fn columns(row: Rect) -> Columns {
    let label = (row.width() * SHARE_OF_THE_LABELS).clamp(NARROWEST_LABELS, WIDEST_LABELS);
    let begins = row.left() + label.min(row.width());
    let half = (row.right() - begins) * 0.5;

    Columns {
        label: row.with_max_x(begins),
        sides: [0.0, half].map(|from| {
            row.with_min_x(begins + from)
                .with_max_x(begins + from + half - look::TIGHT)
        }),
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.replace('\n', " "),
        Value::Float(number) => number.to_string(),

        Value::Array(values) => {
            let each: Vec<String> = values.iter().map(plain).collect();

            each.join(", ")
        }

        value => value.to_string(),
    }
}

fn some_of<'a>(ids: impl IntoIterator<Item = &'a Id>) -> String {
    let ids: Vec<&str> = ids.into_iter().map(Id::as_str).collect();
    let named = ids[..ids.len().min(MOST_NAMED)].join(", ");

    match ids.len().saturating_sub(MOST_NAMED) {
        0 => named,
        more => format!("{named} and {more} more"),
    }
}

fn fields_said(table: &Table) -> String {
    if table.is_empty() {
        return "As it is unsaid".to_owned();
    }

    let fields: Vec<String> = table
        .iter()
        .map(|(field, value)| format!("{} {}", field.replace('_', " "), plain(value)))
        .collect();

    fields.join(", ")
}

fn hangs(table: &Table) -> String {
    let hung: Vec<String> = table
        .iter()
        .filter(|(_, from)| from.as_str().is_some_and(|from| !from.is_empty()))
        .map(|(id, from)| format!("{id} hangs from {}", plain(from)))
        .collect();

    if hung.is_empty() {
        "Hang from nothing".to_owned()
    } else {
        hung.join(", ")
    }
}

fn name_of(entity: Option<&Id>) -> String {
    entity.map_or_else(|| "The scene".to_owned(), Id::to_string)
}

impl Told<'_> {
    fn is_a_change(&self) -> bool {
        self.entity.is_some_and(Id::is_inside)
    }

    fn label(&self) -> String {
        match self.over {
            Over::Entity => "All of it".to_owned(),
            Over::Ring => "Hang from one another".to_owned(),
            Over::Name => "Name".to_owned(),
            Over::Parent => "Hangs from".to_owned(),
            Over::Order => "Stands by".to_owned(),
            Over::From => "Prefab".to_owned(),
            Over::Part(part) => look::spoken(part),

            Over::Field { part, field } => {
                format!("{} {}", look::spoken(part), field.replace('_', " "))
            }
        }
    }

    fn says(&self) -> Option<&'static str> {
        match self.over {
            Over::Part(part) => self.registry.part(part).map(|part| part.says),

            Over::Field { part, field } => {
                let part = self.registry.part(part)?;

                part.fields
                    .iter()
                    .find(|known| known.name == field)
                    .map(|field| field.says)
            }

            Over::Entity | Over::Ring | Over::Name | Over::Parent | Over::Order | Over::From => {
                None
            }
        }
    }

    fn unsaid(&self) -> String {
        if self.is_a_change() {
            return "As in its prefab".to_owned();
        }

        let known = match self.over {
            Over::Field { part, field } => self
                .registry
                .part(part)
                .and_then(|part| part.within(&Table::new(), field))
                .and_then(|value| value.written()),

            _ => None,
        };

        match known {
            Some(value) if plain(&value).is_empty() => "Nothing".to_owned(),
            Some(value) => format!("{}, unsaid", plain(&value)),
            None => self.without().to_owned(),
        }
    }

    const fn without(&self) -> &'static str {
        match self.over {
            Over::Entity => "Deleted",
            Over::Ring | Over::Parent => "Nothing",
            Over::Name => "No name",
            Over::Order => "Its ID",
            Over::From => "No prefab",
            Over::Part(_) => "Taken away",
            Over::Field { .. } => "Unsaid",
        }
    }

    fn said(&self, stand: &Stand) -> String {
        match (stand, self.over) {
            (Stand::Unsaid, _) => self.unsaid(),
            (Stand::TakenAway, _) => self.without().to_owned(),
            (Stand::Said(Value::Table(hung)), Over::Ring) => hangs(hung),
            (Stand::Said(Value::Table(table)), Over::Part(_)) => fields_said(table),

            (Stand::Said(Value::Table(written)), Over::Entity) => {
                let parts: Vec<&str> = written
                    .iter()
                    .filter(|(_, value)| value.is_table())
                    .map(|(name, _)| name.as_str())
                    .collect();
                let added = if self.is_a_change() {
                    "Changed"
                } else {
                    "Added"
                };

                if parts.is_empty() {
                    added.to_owned()
                } else {
                    format!("{added}, with {}", parts.join(", "))
                }
            }

            (Stand::Said(value), _) => plain(value),
        }
    }
}

fn in_full(stand: &Stand) -> Option<String> {
    let Stand::Said(Value::Table(written)) = stand else {
        return None;
    };

    let lines: Vec<String> = written
        .iter()
        .map(|(name, value)| match value {
            Value::Table(fields) => format!("{}: {}", look::spoken(name), fields_said(fields)),
            value => format!("{}: {}", look::spoken(name), plain(value)),
        })
        .collect();

    Some(lines.join("\n")).filter(|lines| !lines.is_empty())
}

fn said_of(conflict: &Conflict, whose: Whose, registry: &Registry) -> String {
    let told = Told {
        entity: conflict.entity.as_ref(),
        over: &conflict.over,
        registry,
    };
    let stand = conflict.stand(whose);
    let is_kept = conflict.over == Over::Entity
        && matches!(stand, Stand::Said(_))
        && *conflict.stand(whose.other()) == Stand::TakenAway;

    if !is_kept {
        return told.said(stand);
    }

    let others: Vec<&Id> = conflict
        .because
        .iter()
        .filter(|id| conflict.entity.as_ref() != Some(*id))
        .collect();

    if others.is_empty() {
        "Kept, as changed".to_owned()
    } else {
        format!("Kept, for {}", some_of(others))
    }
}

fn reaches_beyond(conflict: &Conflict) -> usize {
    conflict.with.iter().filter(|id| !id.is_inside()).count()
}

fn asked_in_rows(conflicts: &[Conflict]) -> Vec<Row> {
    let mut of_each: BTreeMap<Option<&Id>, BTreeSet<usize>> = BTreeMap::new();

    for (at, conflict) in conflicts.iter().enumerate() {
        of_each
            .entry(conflict.entity.as_ref())
            .or_default()
            .insert(at);
    }

    of_each
        .into_values()
        .flat_map(|asked| {
            let each: Vec<Row> = asked.iter().copied().map(Row::Asked).collect();

            [Row::Entity(asked)].into_iter().chain(each)
        })
        .collect()
}

fn told_in_rows(alone: &[Alone]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut last = None;

    for (at, told) in alone.iter().enumerate() {
        if last != Some(&told.entity) {
            rows.push(Row::Entity([at].into()));
            last = Some(&told.entity);
        }

        rows.push(Row::Told(at));
    }

    rows
}

fn cell(ui: &mut Ui, within: Rect, said: &str, name: &str, is_on: Option<bool>) -> egui::Response {
    let id = ui.scope_id().with(name);
    let response = ui.interact(within, id, Sense::click());

    let (fill, colour) = match (is_on, response.hovered()) {
        (Some(true), _) => (look::CHOSEN, look::BRIGHT),
        (_, true) => (look::RAISED, look::BRIGHT),
        (Some(false), false) => (egui::Color32::TRANSPARENT, look::DIM),
        (None, false) => (egui::Color32::TRANSPARENT, look::TEXT),
    };

    ui.painter().rect_filled(within, look::ROUND, fill);
    look::name(ui, within.shrink2(vec2(look::SMALL, 0.0)), said, colour);
    look::ring(ui, &response, within);
    look::named(ui, &response, name);

    response
}

impl Conflicts {
    pub fn are_of(&mut self, merge: Option<CommitId>) {
        if self.of != merge {
            self.of = merge;
            self.answers.clear();
        }
    }

    fn given(&mut self, file: &str, merge: &Merge) -> &mut Vec<Option<Whose>> {
        let given = self.answers.entry(file.to_owned()).or_default();

        given.resize(merge.conflicts.len(), None);
        given
    }

    pub fn answers_to(&mut self, file: &str, merge: &Merge) -> Option<Vec<Whose>> {
        self.given(file, merge).iter().copied().collect()
    }

    pub fn head(
        &mut self,
        ui: &mut Ui,
        file: &str,
        merge: &Merge,
        is_free: bool,
        asks: &mut Vec<Ask>,
    ) {
        let unanswered = self
            .given(file, merge)
            .iter()
            .filter(|answer| answer.is_none())
            .count();

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            let sorts = [
                (
                    Showing::Asked,
                    format!("{} in question", merge.conflicts.len()),
                    "What both sides changed, each to something else",
                ),
                (
                    Showing::Alone,
                    format!("{} merged", merge.alone.len()),
                    "What one side alone changed, or both alike, merged by itself",
                ),
                (
                    Showing::Text,
                    "Text".to_owned(),
                    "The lines of the file that differ between the two",
                ),
            ];

            look::segments(ui, |ui| {
                for (showing, name, hint) in sorts {
                    look::choice(ui, &mut self.showing, showing, name).on_hover_text(hint);
                }
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = match unanswered {
                    0 => format!("Write {file} with every answer in it, and settle it so"),
                    1 => "1 question has no answer yet".to_owned(),
                    count => format!("{count} questions have no answer yet"),
                };

                let settles = look::primary(ui, is_free && unanswered == 0, Button::new(SETTLES))
                    .on_hover_text(&hint)
                    .on_disabled_hover_text(&hint);

                if settles.clicked() {
                    asks.push(Ask::SettleByEntity(file.to_owned()));
                }
            });
        });
        look::rule(ui);
    }

    pub fn show(&mut self, ui: &mut Ui, file: &str, merge: &Merge, registry: &Registry) {
        let is_asked = self.showing == Showing::Asked;
        let answers = self.given(file, merge);

        if is_asked && merge.conflicts.is_empty() {
            look::nothing(
                ui,
                Icon::Check,
                "Nothing in question: everything merged by itself",
                "",
            );

            return;
        }

        if !is_asked && merge.alone.is_empty() {
            look::nothing(ui, Icon::Check, "Nothing was changed by one side alone", "");

            return;
        }

        let rows = if is_asked {
            asked_in_rows(&merge.conflicts)
        } else {
            told_in_rows(&merge.alone)
        };
        let over = row(ui).0;

        let scrolled = ScrollArea::vertical()
            .id_salt((file, is_asked))
            .auto_shrink(false)
            .show_rows(ui, ROW, rows.len(), |ui, seen| {
                for row in &rows[seen] {
                    match row {
                        Row::Entity(asked) if is_asked => {
                            entity(ui, merge, asked, answers);
                        }

                        Row::Entity(told) => {
                            let told = told.first().and_then(|at| merge.alone.get(*at));

                            if let Some(told) = told {
                                band(ui, &name_of(told.entity.as_ref()));
                            }
                        }

                        Row::Asked(at) => {
                            asked(ui, &merge.conflicts[*at], registry, &mut answers[*at]);
                        }

                        Row::Told(at) => told(ui, &merge.alone[*at], registry),
                    }
                }
            });

        let over = columns(over.with_max_x(scrolled.inner_rect.right()));

        if is_asked {
            all_at_once(ui, &over, answers);
        } else {
            sides_over_columns(ui, &over);
        }
    }
}

fn row(ui: &mut Ui) -> (Rect, egui::Response) {
    ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover())
}

fn band(ui: &mut Ui, name: &str) -> Columns {
    let (rect, response) = row(ui);
    let columns = columns(rect);

    ui.painter().rect_filled(rect, 0.0, look::RAISED);
    look::named_in(
        ui,
        columns
            .label
            .with_min_x(rect.left() + look::PAD)
            .with_max_x(columns.label.right() - look::GAP),
        name,
        look::TEXT,
        look::medium(),
    );
    response.on_hover_text(name);

    columns
}

fn all_at_once(ui: &mut Ui, columns: &Columns, answers: &mut [Option<Whose>]) {
    let answered = answers.iter().flatten().count();

    look::name(
        ui,
        columns.label.with_min_x(columns.label.left() + look::PAD),
        &format!("{answered} of {} answered", answers.len()),
        look::DIM,
    );

    for (whose, within) in Whose::BOTH.into_iter().zip(columns.sides) {
        let is_on = answers.iter().all(|answer| *answer == Some(whose));
        let pressed = cell(
            ui,
            within,
            all_of(whose),
            all_of(whose),
            is_on.then_some(true),
        )
        .on_hover_text(format!(
            "Answer every question with {}; what merged by itself stays",
            of(whose)
        ));

        if pressed.clicked() {
            answers.fill(Some(whose));
        }
    }
}

fn sides_over_columns(ui: &mut Ui, columns: &Columns) {
    for (whose, within) in Whose::BOTH.into_iter().zip(columns.sides) {
        look::name(
            ui,
            within.shrink2(vec2(look::SMALL, 0.0)),
            &format!("Changed by {}", of(whose)),
            look::DIM,
        );
    }
}

fn entity(ui: &mut Ui, merge: &Merge, asked: &BTreeSet<usize>, answers: &mut [Option<Whose>]) {
    let Some(first) = asked.first().map(|at| &merge.conflicts[*at]) else {
        return;
    };

    let beyond: usize = asked
        .iter()
        .map(|at| reaches_beyond(&merge.conflicts[*at]))
        .sum();
    let id = name_of(first.entity.as_ref());
    let name = match beyond {
        0 => id.clone(),
        beyond => format!("{id} and {beyond} more"),
    };

    let columns = band(ui, &name);

    for (whose, within) in Whose::BOTH.into_iter().zip(columns.sides) {
        let is_all = asked.iter().all(|at| answers[*at] == Some(whose));
        let is_none = asked.iter().all(|at| answers[*at].is_none());

        let is_on = if is_none { None } else { Some(is_all) };

        let pressed = cell(
            ui,
            within,
            side(whose),
            &format!("{id}: {}", of(whose)),
            is_on,
        )
        .on_hover_text(format!(
            "Take all that is in question of {name} from {}; what merged by itself stays",
            of(whose)
        ));

        if pressed.clicked() {
            for at in asked {
                answers[*at] = Some(whose);
            }
        }
    }
}

fn labelled(ui: &mut Ui, told: &Told<'_>) -> Columns {
    let (rect, response) = row(ui);
    let columns = columns(rect);
    let label = told.label();

    look::name(
        ui,
        columns
            .label
            .with_min_x(rect.left() + look::PAD + look::INDENT)
            .with_max_x(columns.label.right() - look::GAP),
        &label,
        look::QUIET,
    );

    match told.says() {
        Some(says) => response.on_hover_text(format!("{label}\n{says}")),
        None => response.on_hover_text(label),
    };

    columns
}

fn asked(ui: &mut Ui, conflict: &Conflict, registry: &Registry, answer: &mut Option<Whose>) {
    let told = Told {
        entity: conflict.entity.as_ref(),
        over: &conflict.over,
        registry,
    };
    let columns = labelled(ui, &told);
    let id = name_of(conflict.entity.as_ref());

    for (whose, within) in Whose::BOTH.into_iter().zip(columns.sides) {
        let said = said_of(conflict, whose, registry);
        let name = format!("{id}, {}: {}", told.label(), of(whose));
        let is_on = answer.map(|answer| answer == whose);

        let whole = in_full(conflict.stand(whose))
            .filter(|_| conflict.over == Over::Entity)
            .map_or_else(String::new, |whole| format!("\n{whole}"));

        let pressed = cell(ui, within, &said, &name, is_on)
            .on_hover_text(format!("{said}{whole}\nTake this one, {}", of(whose)));

        if pressed.clicked() {
            *answer = Some(whose);
        }
    }
}

fn told(ui: &mut Ui, alone: &Alone, registry: &Registry) {
    let told = Told {
        entity: alone.entity.as_ref(),
        over: &alone.over,
        registry,
    };
    let columns = labelled(ui, &told);
    let said = told.said(&alone.becomes);

    for (whose, within) in Whose::BOTH.into_iter().zip(columns.sides) {
        if alone.by.is_none_or(|by| by == whose) {
            look::name(
                ui,
                within.shrink2(vec2(look::SMALL, 0.0)),
                &said,
                look::TEXT,
            );
        }
    }
}

pub fn why_it_is_whole(ui: &mut Ui, why: &str) {
    look::head(ui, |ui| {
        let said = format!("Settled whole: {why}");

        ui.add(Label::new(RichText::new(&said).color(look::WARNING)).truncate())
            .on_hover_text(why);
    });
    look::rule(ui);
}
