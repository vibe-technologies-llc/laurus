use laurus_scene::Met;
use serde::Serialize;
use serde_json::json;

use super::{Document, Names, named};
use crate::{
    error::Result,
    mods::{AmissOver, CheckedOver, FoundOver, LeftOut, Note},
    uses::{Finding, Found, Unread, Uses},
};

#[derive(Serialize)]
struct Checked {
    broken: usize,
    of: usize,
    findings: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    kind: &'static str,
    fails: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity: Option<String>,
    #[serde(flatten)]
    names: Names,
    said: String,
}

fn of_the_unread(why: &Unread) -> &'static str {
    match why {
        Unread::File { .. } => "file",
        Unread::TooLarge { .. } => "too_large",
        Unread::Table { .. } => "table",
        Unread::Written { .. } => "written",
        Unread::Words { .. } => "words",
        Unread::Word { .. } => "word",
        Unread::Story { .. } => "story",
        Unread::Condition { .. } => "condition",
        Unread::Script { .. } => "script",
        Unread::ToolScript { .. } => "tool_script",
        Unread::Tool { .. } => "tool",
        Unread::Code { .. } => "code",
        Unread::Asset { .. } => "asset",
        Unread::Sound { .. } => "sound",
        Unread::NoPicture => "no_picture",
        Unread::OfNoKind => "of_no_kind",
    }
}

fn of_the_met(met: &Met) -> (&'static str, Names) {
    match met {
        Met::NotThere { at, taken_by } => (
            "not_there",
            named([("at", json!(at)), ("taken_by", json!(taken_by))]),
        ),
        Met::ByBoth { at, earlier } => (
            "by_both",
            named([("at", json!(at)), ("earlier", json!(earlier))]),
        ),
        Met::AlreadyThere { at } => ("already_there", named([("at", json!(at))])),
        Met::MakesNoSense { at } => ("makes_no_sense", named([("at", json!(at))])),
        Met::OfAnotherVersion {
            at,
            written_for,
            is,
        } => (
            "of_another_version",
            named([
                ("at", json!(at)),
                ("written_for", json!(written_for)),
                ("is", json!(is)),
            ]),
        ),
    }
}

fn of_the_note(note: &Note) -> (&'static str, Names) {
    match note {
        Note::AlsoBroughtBy { file: _, other } => {
            ("also_brought_by", named([("other", json!(other))]))
        }

        Note::Met { file: _, met } => {
            let (met, mut names) = of_the_met(met);

            names.insert("met".to_owned(), json!(met));

            ("met", names)
        }

        Note::ChangesUnread { file: _ } => ("changes_unread", Names::new()),
        Note::NothingToChange { file: _ } => ("nothing_to_change", Names::new()),
        Note::CannotBeChanged { file: _ } => ("cannot_be_changed", Names::new()),
        Note::BringsCodeForTheCard => ("brings_code_for_the_card", Names::new()),
        Note::BringsAProject => ("brings_a_project", Names::new()),
    }
}

fn of_the_left_out(why: &LeftOut) -> (&'static str, Names) {
    match why {
        LeftOut::Unreadable => ("unreadable", Names::new()),
        LeftOut::ForAnotherGame { game } => ("for_another_game", named([("game", json!(game))])),

        LeftOut::ForOtherReleases { lowest, highest } => {
            let mut names = Names::new();

            if let Some(lowest) = lowest {
                names.insert("lowest".to_owned(), json!(lowest.to_string()));
            }

            if let Some(highest) = highest {
                names.insert("highest".to_owned(), json!(highest.to_string()));
            }

            ("for_other_releases", names)
        }

        LeftOut::TurnedOnAs { release } => ("turned_on_as", named([("release", json!(release))])),
        LeftOut::Lacks { needs } => ("lacks", named([("needs", json!(needs))])),
        LeftOut::CannotBeWith { other } => ("cannot_be_with", named([("other", json!(other))])),
        LeftOut::KeptTheGameFromOpening => ("kept_the_game_from_opening", Names::new()),
    }
}

fn of_the_rules(amiss: &laurus_asset::AmissInRules) -> (&'static str, Names) {
    use laurus_asset::AmissInRules as Amiss;

    match amiss {
        Amiss::Unknown { key } => ("unknown", named([("key", json!(key))])),
        Amiss::NotRules => ("not_rules", Names::new()),
        Amiss::TooManyRules { most } => ("too_many_rules", named([("most", json!(most))])),
        Amiss::Unnamed { rule } => ("unnamed", named([("rule", json!(rule))])),
        Amiss::LeadsOut { rule, named: leads } => (
            "leads_out",
            named([("rule", json!(rule)), ("named", json!(leads))]),
        ),
        Amiss::TooLong { rule } => ("too_long", named([("rule", json!(rule))])),
        Amiss::UnknownOfARule { rule, key } => (
            "unknown_of_a_rule",
            named([("rule", json!(rule)), ("key", json!(key))]),
        ),
        Amiss::OutOfRange { rule, field } => (
            "out_of_range",
            named([("rule", json!(rule)), ("field", json!(field.key()))]),
        ),
        Amiss::SaysNothing { rule } => ("says_nothing", named([("rule", json!(rule))])),
    }
}

fn of_the_finding(finding: &Finding) -> (&'static str, Names) {
    match finding {
        Finding::DoesNotRead { why } => {
            ("does_not_read", named([("why", json!(of_the_unread(why)))]))
        }

        Finding::NoSuchFile { file } => ("no_such_file", named([("missing", json!(file))])),
        Finding::NoSuchFileInATable { key, file } => (
            "no_such_file_in_a_table",
            named([("key", json!(key)), ("missing", json!(file))]),
        ),
        Finding::NoSuchPack { name } => ("no_such_pack", named([("pack", json!(name))])),
        Finding::NoSuchGroup { field, name, .. } => (
            "no_such_group",
            named([("field", json!(field)), ("group", json!(name))]),
        ),
        Finding::GroupLeftOut { why } => ("group_left_out", named([("group", json!(why.name()))])),
        Finding::NoSuchEntity { field, id } => (
            "no_such_entity",
            named([("field", json!(field)), ("id", json!(id))]),
        ),
        Finding::NoColourToMean { field, id } => (
            "no_colour_to_mean",
            named([("field", json!(field)), ("id", json!(id))]),
        ),
        Finding::NoneKnownAs { name } => ("none_known_as", named([("name", json!(name))])),
        Finding::ChangesNothing { id } => ("changes_nothing", named([("id", json!(id.as_str()))])),
        Finding::NoSuchClip { clip, model } => (
            "no_such_clip",
            named([("clip", json!(clip)), ("model", json!(model))]),
        ),
        Finding::NoSuchWords { key } => ("no_such_words", named([("key", json!(key))])),

        Finding::MarkNotUnderstood { mark, said_in } => {
            let mut names = named([("mark", json!(mark))]);

            if let Some(said_in) = said_in {
                names.insert("language".to_owned(), json!(said_in.language.to_string()));
                names.insert("key".to_owned(), json!(said_in.key));
            }

            ("mark_not_understood", names)
        }

        Finding::ColoursThatDoNotRead => ("colours_that_do_not_read", Names::new()),
        Finding::NoSuchJoint { joint, model } => (
            "no_such_joint",
            named([("joint", json!(joint)), ("model", json!(model))]),
        ),
        Finding::NoSuchShape { shape, model } => (
            "no_such_shape",
            named([("shape", json!(shape)), ("model", json!(model))]),
        ),
        Finding::NoSuchPiece { piece, model } => (
            "no_such_piece",
            named([("piece", json!(piece)), ("model", json!(model))]),
        ),
        Finding::NoSuchPicture {
            piece,
            picture,
            model,
        } => (
            "no_such_picture",
            named([
                ("piece", json!(piece)),
                ("picture", json!(picture)),
                ("model", json!(model)),
            ]),
        ),
        Finding::NotKnownUntilCooked => ("not_known_until_cooked", Names::new()),

        Finding::NoEntitySeemsSought { id } => {
            ("no_entity_seems_sought", named([("id", json!(id))]))
        }

        Finding::NothingNamesIt => ("nothing_names_it", Names::new()),
        Finding::HoldsTheSameAs { file, bytes } => (
            "holds_the_same_as",
            named([("same_as", json!(file)), ("bytes", json!(bytes))]),
        ),
        Finding::RecordedFasterThanPlayed { rate, played } => (
            "recorded_faster_than_played",
            named([("rate", json!(rate)), ("played", json!(played))]),
        ),
        Finding::WiderThanShown { across, shown } => (
            "wider_than_shown",
            named([("across", json!(across)), ("shown", json!(shown))]),
        ),
        Finding::DarkerThanReal { share } => ("darker_than_real", named([("share", json!(share))])),

        Finding::BrighterThanReal { share } => {
            ("brighter_than_real", named([("share", json!(share))]))
        }

        Finding::HalfAMetal { share } => ("half_a_metal", named([("share", json!(share))])),

        Finding::AmissInARule { amiss } => {
            let (amiss, mut names) = of_the_rules(amiss);

            names.insert("amiss".to_owned(), json!(amiss));

            ("amiss_in_a_rule", names)
        }

        Finding::ARuleNamesNothing { named: of } => {
            ("a_rule_names_nothing", named([("named", json!(of))]))
        }

        Finding::ARuleMeansNothing { named: of, field } => (
            "a_rule_means_nothing",
            named([("named", json!(of)), ("field", json!(field.key()))]),
        ),
        Finding::NotHeldTo { across, most } => (
            "not_held_to",
            named([("across", json!(across)), ("most", json!(most))]),
        ),
        Finding::GreenNotTurnedOver => ("green_not_turned_over", Names::new()),

        Finding::RoleNotChanged { as_numbers } => (
            "role_not_changed",
            named([("as_numbers", json!(as_numbers))]),
        ),

        Finding::NotPackedInBlocks => ("not_packed_in_blocks", Names::new()),

        Finding::NoSuchNodeLeftOut { named: node } => {
            ("no_such_node_left_out", named([("named", json!(node))]))
        }

        Finding::KeptInStepWithItsFilm => ("kept_in_step_with_its_film", Names::new()),

        Finding::QuietAllThrough { under } => {
            ("quiet_all_through", named([("under", json!(under))]))
        }

        Finding::OfAMod { note } => {
            let (note, mut names) = of_the_note(note);

            names.insert("note".to_owned(), json!(note));

            ("of_a_mod", names)
        }
    }
}

fn entry_of_a_found(found: &Found) -> Entry {
    let (kind, names) = of_the_finding(&found.is);

    Entry {
        kind,
        fails: found.is.is_broken(),
        file: Some(found.at.file.clone()),
        line: found.at.line,
        entity: found.at.entity.as_ref().map(|id| id.as_str().to_owned()),
        names,
        said: found.is.to_string(),
    }
}

fn entry_of_a_found_over(found: &FoundOver) -> Entry {
    let (kind, mut names, file) = match &found.is {
        AmissOver::LeftOut(why) => {
            let (kind, names) = of_the_left_out(why);

            (kind, names, None)
        }

        AmissOver::Note(note) => {
            let (kind, names) = of_the_note(note);

            (kind, names, note.file().map(str::to_owned))
        }
    };

    names.insert("mod".to_owned(), json!(found.mod_name));

    Entry {
        kind,
        fails: found.fails(),
        file,
        line: None,
        entity: None,
        names,
        said: found.to_string(),
    }
}

impl Uses {
    pub fn document(&self) -> Result<Document> {
        Document::of(Checked {
            broken: self.how_many_are_broken(),
            of: self.found.len(),
            findings: self.found.iter().map(entry_of_a_found).collect(),
        })
    }
}

impl CheckedOver {
    pub fn document(&self) -> Result<Document> {
        Document::of(Checked {
            broken: self.how_many_fail(),
            of: self.files,
            findings: self.findings.iter().map(entry_of_a_found_over).collect(),
        })
    }
}
