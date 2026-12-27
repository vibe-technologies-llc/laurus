use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Component, Path},
};

use laurus_runtime::{
    Came, Folders, Found, OwnTools, Planned, PlannedFile, Rehearsed, ToolFile, Uses, Where,
    slots_of_a_model,
};
use laurus_scene::{
    Differs, Field, Id, Material, MaterialFile, Part as _, Parts, Place, Registered, Registry,
    Said, Scene, Standing, View, Wears, Written,
};
use laurus_script::{Kind as Takes, Row, Said as Kept};
use serde_json::{Map, Value, json};
use toml::Table;

use super::{
    held::{Held, Open, entity_in},
    lowering::Lowered,
    nodes::{self, Lore},
    refusal::{Near, Refusal, Result},
    stories::{self, Format},
    values,
};
use crate::{
    document::{PARTS_OF_THE_WHOLE, WhatDiffers},
    files::{Kind, OfTheGame},
    log::Message,
};

pub const MOST_LETTERS_OF_A_TEXT: usize = 2000;

const A_FILE: &str = "a file of the project, which model.wears names";
const DIFFERS_INSIDE: &str = "differs_from_its_prefab";
const ADDED_TO: &str = "added_to";
const THE_PREFAB_SAYS_INSTEAD: &str = "its_prefab_says_instead";
const MOST_DIFFERING_TOLD: usize = 200;
const MOST_VIEWS: usize = 50;
const MOST_CASES_TOLD: usize = 200;
const MOST_LINES_SAID_BY_A_CASE: usize = 20;
const MOST_MESSAGES: usize = 200;
const MOST_SLOTS: usize = 64;
const MODEL: &str = "model";
const FILE: &str = "file";
const WEARS: &str = "wears";
const FINDINGS: &str = "findings";
const LISTS_OF_A_WORDS_REPORT: [&str; 3] = [FINDINGS, "unasked", "unlettered"];

#[derive(Clone, Debug, Default)]
pub struct Page<'a> {
    pub contains: Option<&'a str>,
    pub after: Option<&'a str>,
    pub limit: usize,
}

struct Paged<T> {
    rows: Vec<T>,
    found: usize,
    next: Option<String>,
}

fn is_sought(row: &Value, page: &Page<'_>) -> bool {
    page.contains.is_none_or(|sought| {
        row["said"]
            .as_str()
            .is_some_and(|said| said.to_lowercase().contains(&sought.to_lowercase()))
            || row["table"]
                .as_str()
                .is_some_and(|table| table.contains(sought))
    })
}

pub fn words_lacking(mut told: Value, page: &Page<'_>) -> Value {
    let mut left_out = Map::new();

    for list in LISTS_OF_A_WORDS_REPORT {
        let sought: Vec<Value> = told[list]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|row| is_sought(row, page))
            .cloned()
            .collect();
        let found = sought.len();

        if list == FINDINGS {
            told["how_many_match"] = found.into();
        }

        left_out.insert(list.to_owned(), found.saturating_sub(page.limit).into());
        told[list] = sought.into_iter().take(page.limit).collect();
    }

    told["left_out"] = left_out.into();
    told
}

pub fn planned(planned: &Planned, page: &Page<'_>) -> Value {
    let mut kinds: BTreeMap<&'static str, (usize, u64)> = BTreeMap::new();

    for file in &planned.files {
        let kind = kinds.entry(file.kind.name()).or_default();

        kind.0 += 1;
        kind.1 += file.bytes;
    }

    let mut largest: Vec<&PlannedFile> = planned
        .files
        .iter()
        .filter(|file| {
            page.contains
                .is_none_or(|sought| file.name.to_lowercase().contains(&sought.to_lowercase()))
        })
        .collect();

    largest.sort_by(|one, other| {
        other
            .bytes
            .cmp(&one.bytes)
            .then_with(|| one.name.cmp(&other.name))
    });

    json!({
        "bytes": planned.files.iter().map(|file| file.bytes).sum::<u64>(),
        "how_many_files": planned.files.len(),
        "kinds": kinds
            .into_iter()
            .map(|(kind, (files, bytes))| json!({ "kind": kind, "files": files, "bytes": bytes }))
            .collect::<Vec<_>>(),
        "largest": largest
            .into_iter()
            .take(page.limit)
            .map(|file| json!({
                "name": file.name,
                "kind": file.kind.name(),
                "bytes": file.bytes,
                "is_cooked": file.is_cooked,
            }))
            .collect::<Vec<_>>(),
        "missing": planned.missing,
        "voices_lacking": planned
            .voices_lacking
            .iter()
            .map(|(language, names)| (language.to_string(), json!(names)))
            .collect::<serde_json::Map<_, _>>(),
    })
}

fn paged<T>(
    page: &Page<'_>,
    all: impl Iterator<Item = (String, T)>,
    row: impl Fn(&str, T) -> Value,
) -> Paged<Value> {
    let mut paged = Paged {
        rows: Vec::new(),
        found: 0,
        next: None,
    };
    let mut last = None;

    for (name, one) in all {
        paged.found += 1;

        if page.after.is_some_and(|after| name.as_str() <= after) {
            continue;
        }

        if paged.rows.len() < page.limit {
            paged.rows.push(row(&name, one));
            last = Some(name);
        } else if paged.next.is_none() {
            paged.next.clone_from(&last);
        }
    }

    paged
}

impl Paged<Value> {
    fn told(self, rows: &str) -> Value {
        let mut told = json!({ rows: self.rows, "found": self.found });

        if let Some(next) = self.next {
            told["next_after"] = Value::from(next);
        }

        told
    }
}

fn holds(text: &str, sought: &str) -> bool {
    text.to_lowercase().contains(&sought.to_lowercase())
}

pub fn text(text: &str, is_whole: bool) -> Value {
    let cut = text
        .char_indices()
        .nth(MOST_LETTERS_OF_A_TEXT)
        .filter(|_| !is_whole);

    match cut {
        None => Value::from(text),
        Some((at, _)) => Value::from(format!(
            "{}… ({} more letters; ask with whole_texts)",
            &text[..at],
            text[at..].chars().count()
        )),
    }
}

fn as_json(written: &toml::Value, is_whole: bool) -> Value {
    match written {
        toml::Value::String(said) => text(said, is_whole),
        toml::Value::Integer(number) => Value::from(*number),
        toml::Value::Float(number) => as_short_as_it_is(*number),
        toml::Value::Boolean(flag) => Value::from(*flag),
        toml::Value::Datetime(when) => Value::from(when.to_string()),
        toml::Value::Array(all) => all.iter().map(|one| as_json(one, is_whole)).collect(),
        toml::Value::Table(table) => Value::Object(fields(table, is_whole)),
    }
}

fn as_short_as_it_is(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

fn fields(table: &Table, is_whole: bool) -> Map<String, Value> {
    table
        .iter()
        .map(|(name, value)| (name.clone(), as_json(value, is_whole)))
        .collect()
}

pub fn parts(parts: &Parts, is_whole: bool) -> Value {
    Value::Object(
        parts
            .iter()
            .map(|(name, table)| (name.clone(), Value::Object(fields(table, is_whole))))
            .collect(),
    )
}

fn named(id: &str, written: &Written) -> Map<String, Value> {
    let said = [
        ("name", written.name.as_deref()),
        ("parent", written.parent.as_ref().map(Id::as_str)),
        ("order", written.order.as_ref().map(Id::as_str)),
        ("from", written.from.as_deref()),
    ];

    [("id".to_owned(), Value::from(id))]
        .into_iter()
        .chain(
            said.into_iter()
                .filter_map(|(key, said)| Some((key.to_owned(), Value::from(said?)))),
        )
        .collect()
}

pub fn entity(id: &str, written: &Written, is_whole: bool) -> Value {
    let mut told = named(id, written);

    told.insert("parts".to_owned(), parts(&written.parts, is_whole));
    Value::Object(told)
}

pub fn stands(standing: &Standing) -> Value {
    let place = Standing::default().place_of(standing);

    let all: Map<String, Value> = Place::FIELDS
        .iter()
        .filter_map(|field| {
            let value = place.get(field.name)?.written()?;

            Some((field.name.to_owned(), as_json(&value, true)))
        })
        .collect();

    Value::Object(all)
}

pub fn kept(keeps: &BTreeMap<String, Kept>) -> Value {
    Value::Object(
        keeps
            .iter()
            .map(|(name, said)| {
                let value = said.value().map_or_else(
                    || text(&format!("{said:?}"), false),
                    |value| {
                        value
                            .written()
                            .map_or(Value::Null, |value| as_json(&value, false))
                    },
                );

                (name.clone(), value)
            })
            .collect(),
    )
}

fn case_told(rehearsed: &Rehearsed) -> Value {
    let Rehearsed {
        file,
        case,
        seconds,
        printed,
        came,
    } = rehearsed;

    let mut told = json!({
        "file": file,
        "case": case,
        "holds": matches!(came, Came::Held),
        "seconds": seconds,
    });

    if !printed.is_empty() {
        let shown: Vec<&String> = printed.iter().take(MOST_LINES_SAID_BY_A_CASE).collect();

        told["printed"] = json!(shown);
    }

    match came {
        Came::Held => {}
        Came::PassedOver(why) => told["passed_over"] = why.clone().into(),

        Came::Fell(fell) => {
            told["says"] = fell.to_string().into();

            if let Some((file, at)) = fell.stands_at() {
                told["at"] = json!({ "file": file, "line": at.line });
            }
        }
    }

    told
}

pub fn rehearsed(all: &[Rehearsed]) -> Value {
    let (fallen, others): (Vec<&Rehearsed>, Vec<&Rehearsed>) = all
        .iter()
        .partition(|rehearsed| rehearsed.came.fell().is_some());
    let (passed_over, held): (Vec<&Rehearsed>, Vec<&Rehearsed>) = others
        .into_iter()
        .partition(|rehearsed| matches!(rehearsed.came, Came::PassedOver(_)));
    let how_many_fail = fallen.len();
    let how_many_passed_over = passed_over.len();

    let cases: Vec<Value> = fallen
        .into_iter()
        .chain(passed_over)
        .chain(held)
        .take(MOST_CASES_TOLD)
        .map(case_told)
        .collect();

    json!({
        "cases": cases,
        "how_many": all.len(),
        "how_many_fail": how_many_fail,
        "how_many_passed_over": how_many_passed_over,
    })
}

pub fn said(error: &dyn Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();

    while let Some(because) = cause {
        said.push_str(", because ");
        said.push_str(&because.to_string());
        cause = because.source();
    }

    said
}

fn what_differs_inside(differs: &WhatDiffers) -> Value {
    let otherwise: Map<String, Value> = differs
        .differing
        .iter()
        .take(MOST_DIFFERING_TOLD)
        .map(|(id, differs)| {
            let said = differs.says().iter().map(Said::key).collect();

            (id.to_string(), said)
        })
        .collect();
    let added: Vec<&str> = differs
        .added
        .iter()
        .take(MOST_DIFFERING_TOLD)
        .map(Id::as_str)
        .collect();

    let left_out = differs.differing.len() + differs.added.len() - otherwise.len() - added.len();

    let mut told = json!({ "entities": otherwise, "added": added });

    if left_out > 0 {
        told["more_not_told"] = Value::from(left_out);
    }

    told
}

fn said_by_the_prefab(differs: &Differs) -> Value {
    let says = |said: &Said| {
        let prefab = differs.said.as_ref()?;

        match said {
            Said::Name => prefab.name.clone().map(Value::from),
            Said::From => prefab.from.clone().map(Value::from),
            Said::Parent => prefab.parent.as_ref().map(|id| Value::from(id.as_str())),
            Said::Order => prefab.order.as_ref().map(|id| Value::from(id.as_str())),
            Said::Gone => Some(Value::from(false)),

            Said::Part { part } => prefab
                .parts
                .get(part)
                .map(|table| Value::Object(fields(table, false))),

            Said::Field { part, field } => prefab
                .parts
                .get(part)
                .and_then(|table| table.get(field))
                .map(|value| as_json(value, false)),
        }
    };

    differs
        .says()
        .iter()
        .map(|said| (said.key(), says(said).unwrap_or(Value::Null)))
        .collect::<Map<_, _>>()
        .into()
}

fn of_its_prefab(open: &Open, id: &Id) -> Result<Option<(&'static str, Value)>> {
    let document = &open.document;
    let Some(placed) = document.placed_about(id) else {
        return Ok(None);
    };

    if placed == *id {
        let differs = document
            .what_differs(&placed)?
            .filter(|differs| !differs.is_nothing());

        return Ok(differs.map(|differs| (DIFFERS_INSIDE, what_differs_inside(&differs))));
    }

    if !id.is_in(&placed) {
        return Ok(Some((ADDED_TO, Value::from(placed.as_str()))));
    }

    let differing = document.differing(&placed, Some(id))?;

    Ok(differing
        .get(id)
        .map(|differs| (THE_PREFAB_SAYS_INSTEAD, said_by_the_prefab(differs))))
}

fn is_of_the_project(file: &str) -> bool {
    Path::new(file)
        .components()
        .all(|step| matches!(step, Component::Normal(_) | Component::CurDir))
}

fn slots_worn(written: &Written, slots: &[String]) -> (Vec<Value>, usize) {
    let wears = Wears::read(
        written
            .parts
            .get(MODEL)
            .and_then(|model| model.get(WEARS)?.as_str())
            .unwrap_or_default(),
    );

    let told = slots
        .iter()
        .take(MOST_SLOTS)
        .map(|name| {
            let mut slot = json!({ "name": name });

            if let Some(file) = wears.on(name).filter(|file| is_of_the_project(file)) {
                slot["wears"] = Value::from(file);
            }

            slot
        })
        .collect();

    (told, slots.len().saturating_sub(MOST_SLOTS))
}

pub fn entities(
    open: &Open,
    folders: &Folders,
    ids: &BTreeSet<Id>,
    is_whole: bool,
) -> Result<Vec<Value>> {
    let mut known: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();

    ids.iter()
        .map(|id| {
            let written = entity_in(&open.scene, &open.document, id)?;
            let mut told = entity(id.as_str(), written, is_whole);

            if written.parent.is_some() {
                told["stands_in_the_scene"] = stands(&open.document.standing(id));
            }

            if let Some((key, differs)) = of_its_prefab(open, id)? {
                told[key] = differs;
            }

            let model = written
                .parts
                .get(MODEL)
                .and_then(|model| model.get(FILE)?.as_str())
                .filter(|file| is_of_the_project(file));
            let slots = model.and_then(|file| {
                known
                    .entry(file.to_owned())
                    .or_insert_with(|| slots_of_a_model(open.document.path(), folders, file))
                    .as_deref()
            });

            if let Some(slots) = slots {
                let (slots, left_out) = slots_worn(written, slots);

                told["slots"] = Value::from(slots);

                if left_out > 0 {
                    told["slots_left_out"] = Value::from(left_out);
                }
            }

            Ok(told)
        })
        .collect()
}

pub fn list_of_entities(
    open: &Open,
    page: &Page<'_>,
    part: Option<&str>,
    under: Option<&Id>,
) -> Value {
    let below = under.map(|under| open.document.with_all_below([under.clone()]));

    let matching = open
        .document
        .scene()
        .entities
        .iter()
        .filter(|(id, written)| {
            let is_sought = |sought| {
                holds(id.as_str(), sought)
                    || written
                        .name
                        .as_deref()
                        .is_some_and(|name| holds(name, sought))
            };

            page.contains.is_none_or(is_sought)
                && part.is_none_or(|part| written.parts.contains_key(part))
                && below
                    .as_ref()
                    .is_none_or(|below| below.contains(*id) && under != Some(*id))
        });

    paged(
        page,
        matching.map(|(id, written)| (id.to_string(), written)),
        |id, written| {
            let mut told = named(id, written);

            told.insert(
                "parts".to_owned(),
                written.parts.keys().map(String::as_str).collect(),
            );
            Value::Object(told)
        },
    )
    .told("entities")
}

fn views_of(scene: &Scene) -> Vec<Value> {
    let mut views: Vec<(f64, &Id, &Written)> = scene
        .entities
        .iter()
        .filter_map(|(id, written)| Some((f64::from(written.part::<View>()?.rank), id, written)))
        .collect();

    views.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(other.1)));

    views
        .into_iter()
        .take(MOST_VIEWS)
        .map(|(_, id, written)| Value::from(written.name.as_deref().unwrap_or(id.as_str())))
        .collect()
}

pub fn unsaved(open: &Open) -> Value {
    json!({
        "scene": open.scene,
        "is_unsaved": open.document.is_unsaved(),
        "undo_would_undo": open.document.can_undo(),
        "redo_would_redo": open.document.can_redo(),
    })
}

fn called(open: &Open, id: &Id) -> Value {
    let name = open
        .document
        .scene()
        .entities
        .get(id)
        .and_then(|written| written.name.as_deref());
    let mut told = json!({ "id": id.as_str() });

    if let Some(name) = name {
        told["name"] = Value::from(name);
    }

    told
}

pub fn lowered(open: &Open, lowered: &Lowered) -> Value {
    let all_called =
        |ids: &BTreeSet<Id>| -> Value { ids.iter().map(|id| called(open, id)).collect() };
    let set_down: Vec<Value> = lowered
        .from_and_to
        .iter()
        .map(|(id, [from, to])| {
            let mut told = called(open, id);

            told["came_down_by"] = Value::from(from.at.y - to.at.y);
            told["stands_in_the_scene"] = stands(to);
            told
        })
        .collect();

    let mut told = json!({
        "set_down": set_down,
        "nothing_lies_under": all_called(&lowered.on_nothing),
        "scene": unsaved(open),
    });

    if !lowered.without_a_place.is_empty() {
        told["cannot_be_set_down"] = all_called(&lowered.without_a_place);
        told["why_they_cannot"] = Value::from(
            "each has no place of its own, is held by a joint, or is on the screen alone",
        );
    }

    told
}

pub fn opened(open: &Open, registry: &Registry) -> Value {
    let scene = open.document.scene();
    let mut told = unsaved(open);

    told["entities"] = Value::from(scene.entities.len());
    told["parts_of_the_scene_as_a_whole"] = parts(&scene.whole, false);
    told["views"] = Value::from(views_of(scene));

    let unknown: Vec<&str> = scene.unknown_to(registry).collect();

    if !unknown.is_empty() {
        told["parts_nothing_here_knows"] = Value::from(unknown);
    }

    told
}

fn a_row(row: &Row) -> Value {
    let kind = match &row.kind {
        Takes::Entity => "the id of an entity, or an empty text for none".to_owned(),
        Takes::Chosen => "the entities change_scene is given beside the tool".to_owned(),
        kind => kind.to_string(),
    };
    let first = row
        .first
        .written()
        .map_or(Value::Null, |first| as_json(&first, false));

    json!({ "name": row.name, "says": row.says, "takes": kind, "unsaid_it_is": first })
}

fn a_tool(held: &Held, found: &ToolFile) -> Value {
    match &found.is {
        Ok(tool) => json!({
            "name": tool.about.name,
            "says": tool.about.says,
            "file": found.file,
            "takes": tool.about.takes.iter().map(a_row).collect::<Vec<_>>(),
        }),

        Err(unusable) => json!({
            "file": found.file,
            "cannot_be_run": held.without_places_on_this_machine(&said(unusable)),
        }),
    }
}

pub fn project(held: &Held, page: &Page<'_>, kind: Option<Kind>) -> Value {
    let files = held.ground().files();

    let matching = files
        .all()
        .filter(|found| kind.is_none_or(|kind| found.kind == kind))
        .filter(|found| {
            page.contains
                .is_none_or(|contains| holds(&found.file, contains))
        });
    let mut matching: Vec<(String, Kind)> = matching
        .map(|found| (found.file.clone(), found.kind))
        .collect();

    matching.sort_by(|one, other| one.0.cmp(&other.0));

    let mut told = paged(page, matching.into_iter(), |file, kind| {
        let mut row = json!({ "file": file, "kind": word_of(kind) });

        if let Some(is) = files.is_of_the_game(file) {
            row["of_the_game"] = Value::from(match is {
                OfTheGame::AsItIs => "as_it_is",
                OfTheGame::Changed => "changed_by_the_mod",
            });
        }

        row
    })
    .told("files");

    if let Some(game) = &held.modded {
        told["is_a_mod_of"] = Value::from(game.project.name.as_str());
    }

    told["project"] = Value::from(held.project.project.name.as_str());
    told["opens"] = Value::from(held.project.project.opens.clone());
    told["shares"] = values::shared_by(held);

    let tools = OwnTools::of(&held.project, &held.folders.sources);

    if !tools.all.is_empty() {
        told["tools"] = tools.all.iter().map(|found| a_tool(held, found)).collect();
    }

    told["open_scenes"] = held.all_open().iter().map(unsaved).collect();
    told
}

fn where_it_is(at: &Where) -> Map<String, Value> {
    let said = [
        ("line", at.line.map(Value::from)),
        ("entity", at.entity.as_ref().map(|id| id.as_str().into())),
    ];

    [("file".to_owned(), Value::from(at.file.as_str()))]
        .into_iter()
        .chain(
            said.into_iter()
                .filter_map(|(key, said)| Some((key.to_owned(), said?))),
        )
        .collect()
}

pub fn who_names(uses: &Uses, file: &str, page: &Page<'_>) -> Value {
    let namers = uses.who_names(&[file]);
    let sought = |said: &str| page.contains.is_none_or(|contains| holds(said, contains));

    let rows: Vec<Value> = namers
        .iter()
        .filter(|namer| sought(&namer.to_string()))
        .take(page.limit)
        .map(|namer| Value::Object(where_it_is(&namer.at)))
        .collect();

    json!({ "file": file, "named_by": rows, "how_many_name_it": namers.len() })
}

pub fn found_by(uses: &Uses, page: &Page<'_>) -> Value {
    let (broken, besides): (Vec<&Found>, Vec<&Found>) =
        uses.found.iter().partition(|found| found.is.is_broken());
    let sought = |said: &str| page.contains.is_none_or(|contains| holds(said, contains));

    let rows: Vec<Value> = broken
        .iter()
        .chain(&besides)
        .filter(|found| sought(&found.to_string()))
        .take(page.limit)
        .map(|found| {
            let mut told = where_it_is(&found.at);

            told.insert("says".to_owned(), found.is.to_string().into());
            told.insert("is_broken".to_owned(), found.is.is_broken().into());
            Value::Object(told)
        })
        .collect();

    json!({
        "found": rows,
        "how_many_are_broken": broken.len(),
        "how_many_besides": besides.len(),
    })
}

pub const KINDS: [&str; 18] = [
    "scene", "model", "sound", "script", "picture", "video", "font", "sky", "table", "material",
    "effect", "shader", "values", "profile", "story", "data", "clip", "words",
];

const fn word_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Scene => KINDS[0],
        Kind::Model => KINDS[1],
        Kind::Sound => KINDS[2],
        Kind::Script => KINDS[3],
        Kind::Picture => KINDS[4],
        Kind::Video => KINDS[5],
        Kind::Font => KINDS[6],
        Kind::Sky => KINDS[7],
        Kind::Table => KINDS[8],
        Kind::Material => KINDS[9],
        Kind::Effect => KINDS[10],
        Kind::Shader => KINDS[11],
        Kind::Values => KINDS[12],
        Kind::Profile => KINDS[13],
        Kind::Story => KINDS[14],
        Kind::Data => KINDS[15],
        Kind::Clip => KINDS[16],
        Kind::Words => KINDS[17],
    }
}

pub fn kind_of(word: &str) -> Option<Kind> {
    Kind::ALL.into_iter().find(|kind| word_of(*kind) == word)
}

fn field(field: &Field, unsaid: Option<laurus_scene::Value>) -> Value {
    let unsaid = unsaid
        .and_then(|value| value.written())
        .map_or(Value::Null, |value| as_json(&value, false));

    json!({
        "field": field.name,
        "takes": takes(field),
        "unsaid_it_is": unsaid,
        "says": field.says,
    })
}

pub fn takes(field: &Field) -> String {
    let nothing = if field.may_be_nothing {
        ", or null"
    } else {
        ""
    };

    format!("{}{nothing}", field.kind)
}

pub fn part_named<'a>(registry: &'a Registry, name: &str) -> Result<&'a Registered> {
    registry.part(name).ok_or_else(|| Refusal::NoSuchPart {
        part: name.to_owned(),
        near: Near::to(name, registry.parts().map(|part| part.name)),
    })
}

fn stands_on(part: &Registered) -> &'static str {
    if PARTS_OF_THE_WHOLE.contains(&part.name) {
        "the scene as a whole"
    } else {
        "an entity"
    }
}

pub fn every_part(registry: &Registry) -> Value {
    let all: Vec<Value> = registry
        .parts()
        .map(|part| json!({ "part": part.name, "is_of": stands_on(part), "says": part.says }))
        .chain([
            json!({
                "part": Material::NAME,
                "is_of": A_FILE,
                "says": Material::SAYS,
            }),
            json!({
                "part": values::NAME,
                "is_of": values::IS_OF,
                "says": values::SAYS,
            }),
        ])
        .chain(nodes::ALL.into_iter().map(Lore::told_in_a_line))
        .chain(stories::ALL.into_iter().map(Format::told_in_a_line))
        .collect();

    json!({ "parts": all })
}

fn material_described() -> Value {
    let usual = Material::default();
    let fields: Vec<Value> = Material::FIELDS
        .iter()
        .map(|one| field(one, usual.get(one.name)))
        .collect();

    json!({
        "part": Material::NAME,
        "is_of": A_FILE,
        "says": Material::SAYS,
        "the_file_begins": MaterialFile::default().written(),
        "fields": fields,
    })
}

pub fn parts_described<'a>(
    registry: &Registry,
    names: impl Iterator<Item = &'a str>,
) -> Result<Value> {
    let all: Vec<Value> = names
        .map(|name| {
            if name == Material::NAME {
                return Ok(material_described());
            }

            if let Some(lore) = Lore::named(name) {
                return Ok(lore.described());
            }

            if let Some(format) = Format::named(name) {
                return Ok(format.described());
            }

            if name == values::NAME {
                return Ok(values::described());
            }

            let part = part_named(registry, name)?;
            let fields: Vec<Value> = part
                .fields
                .iter()
                .map(|one| field(one, part.within(&Table::new(), one.name)))
                .collect();

            Ok(json!({
                "part": part.name,
                "is_of": stands_on(part),
                "says": part.says,
                "fields": fields,
            }))
        })
        .collect::<Result<_>>()?;

    Ok(json!({ "parts": all }))
}

pub fn messages(messages: &[Message]) -> Value {
    let left_out = messages.len().saturating_sub(MOST_MESSAGES);

    let first = (left_out > 0).then(|| Value::from(format!("({left_out} earlier ones left out)")));
    let rest = messages.iter().skip(left_out).map(|message| {
        let level = message.level.as_str().to_lowercase();
        let times = if message.times > 1 {
            format!(" (×{})", message.times)
        } else {
            String::new()
        };

        let at = message
            .at
            .map_or_else(String::new, |at| format!("{:.2}s ", at.as_secs_f64()));

        Value::from(format!("{at}{level}: {}{times}", message.said))
    });

    first.into_iter().chain(rest).collect()
}
