use std::collections::BTreeMap;

use laurus_scene::{Registry, Value};

use super::{
    About, Asked, Edits, Kind, MOST_IN_A_LIST_OF_A_TOOL, Misdescribed, OwnTool, Row, Thrown,
    Ungiven, VERBS_OF_TOOLS, Whose, a_tool_begun,
};
use crate::{
    error::Error,
    said::Said,
    script::Script,
    scripting::Scripting,
    tongue::{self, Host},
    verb::Refusal,
    verbs::VERBS,
};

const FILE: &str = "tools/ring.rhai";
const TOOL: &str = "fn tool() { #{ name: \"Ring\" } }\n";

#[derive(Debug, Default)]
pub struct Desk {
    pub asked: Vec<Asked>,
    pub printed: Vec<String>,
    pub warned: Vec<String>,
    pub refuses: bool,
    pub is_stopped: bool,
}

impl Edits for Desk {
    fn does(&mut self, asked: Asked) -> Result<Said, Thrown> {
        if self.refuses {
            return Err(Thrown::by(&Refusal::Gone));
        }

        let one = || Said::Text("post".to_owned());
        let answer = match &asked {
            Asked::Pick(_) => Said::Nothing,
            Asked::IsThere { .. } => Said::Flag(true),
            Asked::NameOf { .. } | Asked::ParentOf { .. } | Asked::FreeId { .. } => one(),

            Asked::Part { .. } | Asked::Standing { .. } | Asked::TableOf { .. } => {
                Said::Table(BTreeMap::new())
            }

            _ => Said::List(vec![one()]),
        };

        self.asked.push(asked);

        Ok(answer)
    }

    fn prints(&mut self, line: &str) {
        self.printed.push(line.to_owned());
    }

    fn warns(&mut self, line: &str) {
        self.warned.push(line.to_owned());
    }

    fn is_stopped(&self) -> bool {
        self.is_stopped
    }
}

fn read(text: &str) -> Result<OwnTool, Error> {
    OwnTool::read(FILE, &[(FILE.to_owned(), text.to_owned())].into())
}

fn described(table: &str) -> Result<About, Misdescribed> {
    let text = format!("fn runs(given) {{}}\nfn tool() {{\n    {table}\n}}\n");

    match read(&text) {
        Ok(tool) => Ok(tool.about),

        Err(Error::NoTool { source, at, .. }) => {
            assert_eq!(at.line, 2);

            Err(*source)
        }

        Err(error) => panic!("{error:?}"),
    }
}

fn with_a_row(row: &str) -> Result<Row, Misdescribed> {
    described(&format!("#{{ name: \"Ring\", takes: [{row}] }}"))
        .map(|mut about| about.takes.remove(0))
}

fn ran(body: &str, desk: Desk) -> (Result<(), Error>, Desk) {
    read(&format!("{TOOL}fn runs(given) {{\n{body}\n}}\n"))
        .expect("a tool")
        .runs(BTreeMap::new(), desk)
}

#[test]
fn a_tool_to_begin_with_reads_under_any_name_it_is_given() {
    for (name, called) in [
        ("Ring", "Ring"),
        ("Lamps \"on\" posts\\\n", "Lamps on posts"),
    ] {
        let tool = read(&a_tool_begun(name)).expect("a tool");

        assert_eq!(tool.about.name, called);
        assert_eq!(tool.about.takes.len(), 3);
    }
}

#[test]
fn a_tool_says_its_name_and_every_kind_of_row_it_takes() {
    let about = described(
        r#"#{ name: "Ring", says: "Sets them out.", key: "Ctrl+Alt+R", takes: [
            #{ name: "radius", kind: "number", first: 2, least: 0.5, most: 9 },
            #{ name: "how_many", kind: "whole", first: 8, least: 1, most: 9.5, says: "How many." },
            #{ name: "called", kind: "text", first: "post" },
            #{ name: "faces_in", kind: "flag", first: true },
            #{ name: "tint", kind: "colour", first: vec(1, 0.5, 0) },
            #{ name: "about", kind: "one_of", of: ["x", "y"], first: "y" },
            #{ name: "centre", kind: "entity" },
            #{ name: "what", kind: "chosen" },
        ] }"#,
    )
    .expect("a tool");

    let kinds: Vec<&str> = about.takes.iter().map(|row| row.kind.word()).collect();

    assert_eq!(
        kinds,
        [
            "number", "whole", "text", "flag", "colour", "one_of", "entity", "chosen"
        ]
    );
    assert_eq!(about.says, "Sets them out.");
    assert_eq!(about.key.as_deref(), Some("Ctrl+Alt+R"));
    assert_eq!(about.takes[1].says, "How many.");
    assert_eq!(
        about.takes[1].kind,
        Kind::Whole {
            least: 1.0,
            most: 9.0
        }
    );
    assert_eq!(about.takes[5].first, Value::Text("y".to_owned()));

    let given = about
        .given(
            &[("how_many".to_owned(), Value::Number(3.0))].into(),
            &["post".to_owned()],
        )
        .expect("what it takes");

    assert_eq!(given["how_many"], Said::Count(3));
    assert_eq!(given["radius"], Said::Number(2.0));
    assert_eq!(given["centre"], Said::Nothing);
    assert_eq!(
        given["what"],
        Said::List(vec![Said::Text("post".to_owned())])
    );
}

#[test]
fn what_a_tool_says_of_itself_wrongly_is_told_with_where_it_says_it() {
    for (table, wrong) in [
        ("3", Misdescribed::NoTable),
        (
            "#{}",
            Misdescribed::Lacks {
                whose: Whose::TheTool,
                what: "name",
            },
        ),
        (
            "#{ name: \"a\", runs: 1 }",
            Misdescribed::TakesNo {
                whose: Whose::TheTool,
                word: "runs".to_owned(),
            },
        ),
        (
            "let name = \"\"; name.pad(61, \"a\"); #{ name: name }",
            Misdescribed::TooLong {
                whose: Whose::TheTool,
                what: "name",
                most: 60,
            },
        ),
        (
            "let rows = []; rows.pad(25, #{}); #{ name: \"a\", takes: rows }",
            Misdescribed::TooMany {
                whose: Whose::TheTool,
                what: "rows",
                most: 24,
            },
        ),
        (
            "#{ name: \"a\", takes: [#{ name: \"b\", kind: \"flag\" }, #{ name: \"b\", kind: \"flag\" }] }",
            Misdescribed::TwoOfOneName {
                name: "b".to_owned(),
            },
        ),
    ] {
        assert_eq!(described(table), Err(wrong), "{table}");
    }

    let row = Whose::TheRow("a".to_owned());

    for (written, wrong) in [
        (
            "#{ name: \"A b\", kind: \"flag\" }",
            Misdescribed::NoNameOfARow {
                name: "A b".to_owned(),
            },
        ),
        (
            "#{ name: \"a\" }",
            Misdescribed::Lacks {
                whose: row.clone(),
                what: "kind",
            },
        ),
        (
            "#{ name: \"a\", kind: \"flag\", least: 1 }",
            Misdescribed::TakesNo {
                whose: row.clone(),
                word: "least".to_owned(),
            },
        ),
        (
            "#{ name: \"a\", kind: \"whole\", least: 1.2, most: 1.8 }",
            Misdescribed::LeastPastMost { whose: row.clone() },
        ),
        (
            "#{ name: \"a\", kind: \"number\", first: 3, most: 2 }",
            Misdescribed::NotToBeginWith {
                whose: row,
                kind: Box::new(Kind::Number {
                    least: -1e7,
                    most: 2.0,
                }),
            },
        ),
    ] {
        assert_eq!(with_a_row(written), Err(wrong), "{written}");
    }

    for written in [
        "3",
        "#{ name: \"a\", kind: \"sound\" }",
        "#{ name: \"a\", kind: \"one_of\", of: [] }",
        "#{ name: \"a\", kind: \"one_of\", of: [\"b\", \"b\"] }",
        "#{ name: \"a\", kind: \"number\", least: 1.0 / 0.0 }",
        "#{ name: \"a\", kind: \"text\", says: \"b\\nc\" }",
    ] {
        assert!(
            matches!(with_a_row(written), Err(Misdescribed::OfAnotherKind { .. })),
            "{written}"
        );
    }
}

#[test]
fn a_script_without_one_of_its_two_functions_is_no_tool() {
    let wrong = |text: &str| match read(text) {
        Err(Error::NoTool { source, .. }) => *source,
        Err(error) => panic!("{error:?}"),
        Ok(tool) => panic!("{:?}", tool.about),
    };

    assert_eq!(wrong("fn runs(given) {}"), Misdescribed::SaysNothing);
    assert_eq!(wrong(TOOL), Misdescribed::RunsNothing);
    assert_eq!(
        wrong(&format!("{TOOL}fn runs() {{}}")),
        Misdescribed::RunsNothing
    );
    assert!(matches!(read("fn tool( {"), Err(Error::NotAScript { .. })));
}

#[test]
fn a_tool_that_is_read_reaches_nothing_and_goes_on_for_no_longer_than_that_takes() {
    let says = |body: &str| {
        read(&format!(
            "fn tool() {{\n{body}\n#{{ name: \"a\" }}\n}}\nfn runs(given) {{}}"
        ))
        .err()
    };

    for call in [
        "add(#{ id: \"a\" });",
        "delete(chosen());",
        "chosen();",
        "table_of(\"prices.toml\");",
        "warns(\"too soon\");",
        "random();",
        "seed(3);",
    ] {
        let error = says(call).expect("it is refused");

        assert!(error.words().contains("nothing is edited yet"), "{error:?}");
        assert_eq!(error.at().line, 2, "{call}");
    }

    let at_the_top = read(&format!("delete(\"post\");\n{TOOL}fn runs(given) {{}}"))
        .err()
        .expect("it is refused");

    assert_eq!(at_the_top.at().line, 1);
    assert!(says("loop {}").is_some());
    assert!(says("print(\"heard by nobody\");").is_none());
    assert!(says("find(\"post\");").is_some());
}

#[test]
fn what_a_tool_asks_for_is_told_in_the_words_a_change_is_made_in() {
    let (went, desk) = ran(
        "set_parts(\"post\", #{ place: #{ at: vec(1, 2, 3) } });
        let id = add(#{ id: free_id(\"post\") });
        hang([id, \"lamp\"], #{ under: \"yard\" });
        delete([]);
        duplicate([]);
        pick(id);
        print(`it is ${id}`);",
        Desk::default(),
    );

    went.expect("it ran");

    assert_eq!(desk.printed, ["it is post"]);

    let text = |text: &str| Said::Text(text.to_owned());
    let table = |table: &[(&str, Said)]| -> BTreeMap<String, Said> {
        table
            .iter()
            .map(|(name, said)| ((*name).to_owned(), said.clone()))
            .collect()
    };
    let at = Said::Table(table(&[("at", Said::Vector(glam::dvec3(1.0, 2.0, 3.0)))]));

    assert_eq!(
        desk.asked,
        [
            Asked::Change {
                does: "set",
                with: table(&[
                    ("entities", Said::List(vec![text("post")])),
                    ("parts", Said::Table(table(&[("place", at)]))),
                ]),
            },
            Asked::FreeId {
                like: "post".to_owned()
            },
            Asked::Change {
                does: "add",
                with: table(&[("id", text("post"))]),
            },
            Asked::Change {
                does: "hang",
                with: table(&[
                    ("entities", Said::List(vec![text("post"), text("lamp")])),
                    ("under", text("yard")),
                ]),
            },
            Asked::Pick(vec!["post".to_owned()]),
        ]
    );
}

#[test]
fn a_change_refused_ends_the_run_whoever_would_catch_it_and_a_question_refused_does_not() {
    let refusing = || Desk {
        refuses: true,
        ..Desk::default()
    };

    let (went, _) = ran("try { chosen(); } catch (why) { print(why); }", refusing());
    let (ended, desk) = ran(
        "try {\n    delete(\"post\");\n} catch { }\nprint(\"after\");",
        refusing(),
    );
    let ended = ended.expect_err("it was ended");

    assert!(went.is_ok(), "{went:?}");
    assert_eq!(ended.at().line, 4);
    assert_eq!(ended.words(), "it is gone");

    let (ended, _) = ran("let id = \"post\";\ndelete(id);", refusing());

    assert_eq!(ended.expect_err("it was ended").at().line, 4);

    assert!(desk.printed.is_empty());
}

#[test]
fn a_run_ends_at_its_budget_and_as_soon_as_it_is_asked_to_stop() {
    let (spent, _) = ran("loop { try { loop {} } catch { } }", Desk::default());
    let (stopped, desk) = ran(
        "try { loop {} } catch { }\nprint(\"after\");",
        Desk {
            is_stopped: true,
            ..Desk::default()
        },
    );

    assert_eq!(spent.expect_err("it was spent").at().line, 2);
    assert_eq!(
        stopped.expect_err("it was stopped").words(),
        Refusal::WasStopped.to_string()
    );
    assert!(desk.printed.is_empty());
}

#[test]
fn a_run_draws_the_same_from_the_same_seed_and_prints_so_many_lines() {
    let draws = |seed: &str| {
        let (went, desk) = ran(
            &format!("{seed}\nprint(random());\nprint(random(4, 5));"),
            Desk::default(),
        );

        went.expect("it ran");
        desk.printed
    };

    assert_eq!(draws("seed(3);"), draws("seed(3);"));
    assert_ne!(draws("seed(3);"), draws("seed(4);"));
    assert_eq!(draws(""), draws(""));
    assert!(draws("")[1].starts_with("4."));

    let (_, desk) = ran("for at in 0..500 { print(at); }", Desk::default());

    assert_eq!(desk.printed.len(), super::MOST_LINES_OF_A_RUN);

    let (went, desk) = ran(
        "for at in 0..60 { print(at); }\nfor at in 0..60 { warns(`w${at}`); }\nlet t = table_of(\"prices.toml\");",
        Desk::default(),
    );

    went.expect("it ran");

    assert_eq!(desk.printed.len(), 60);
    assert_eq!(desk.warned.len(), super::MOST_LINES_OF_A_RUN - 60);
    assert_eq!(
        desk.asked,
        [Asked::TableOf {
            file: "prices.toml".to_owned(),
        }]
    );
}

#[test]
fn what_is_given_to_a_tool_is_held_to_its_rows() {
    let about = described(
        "#{ name: \"a\", takes: [#{ name: \"many\", kind: \"whole\", most: 9 }, #{ name: \"what\", kind: \"chosen\" }] }",
    )
    .expect("a tool");
    let given = |name: &str, value| about.given(&[(name.to_owned(), value)].into(), &[]);

    assert!(given("many", Value::Number(9.0)).is_ok());

    for wrong in [
        Value::Number(9.5),
        Value::Number(10.0),
        Value::Number(f64::NAN),
        Value::Text("9".to_owned()),
    ] {
        assert!(matches!(
            given("many", wrong),
            Err(Ungiven::Unfit { row, .. }) if row == "many"
        ));
    }

    assert!(matches!(
        given("much", Value::Flag(true)),
        Err(Ungiven::NoSuchRow { .. })
    ));
    assert!(matches!(
        given("what", Value::Texts(Vec::new())),
        Err(Ungiven::GivenByChoosing { .. })
    ));
    assert!(matches!(
        about.given(
            &BTreeMap::new(),
            &vec![String::new(); MOST_IN_A_LIST_OF_A_TOOL + 1]
        ),
        Err(Ungiven::TooManyChosen {
            most: MOST_IN_A_LIST_OF_A_TOOL
        })
    ));
}

#[test]
fn a_script_of_the_game_that_asks_for_what_is_a_tools_alone_is_refused_with_a_word() {
    let engine = tongue::engine(
        &std::sync::Arc::new(parking_lot::Mutex::new(Host::default())),
        &std::sync::Arc::new(parking_lot::Mutex::new(Vec::new())),
        VERBS,
    );

    for call in ["chosen()", "delete(\"post\")", "add(#{})", "warns(\"hi\")"] {
        let refused = engine
            .eval::<rhai::Dynamic>(call)
            .expect_err("it is refused")
            .to_string();

        assert!(refused.contains("for a tool of the project"), "{refused}");
    }

    let table_call = engine
        .eval::<rhai::Dynamic>("table_of(\"prices.toml\")")
        .expect_err("registered by the runtime, not refused as tools-alone")
        .to_string();

    assert!(
        !table_call.contains("for a tool of the project"),
        "{table_call}"
    );

    engine
        .run("fn add(what) { what + 1 }\nif add(2) != 3 { throw \"not its own\"; }")
        .expect("a function of its own by that name is its own");
}

#[test]
fn the_reference_and_the_definitions_hold_what_a_tool_can_call_and_say_that_it_is_a_tools() {
    let scripting = Scripting::of(&Registry::default().with::<Script>(), VERBS);

    let [markdown, html] = [
        scripting.reference_in_markdown(),
        scripting.reference_in_html(),
    ];
    let definitions = scripting.definitions();

    for verb in VERBS_OF_TOOLS {
        assert!(markdown.contains(verb.says), "{}", verb.name);
        assert!(html.contains(verb.name), "{}", verb.name);
        assert!(
            definitions.contains(&format!("fn {}(", verb.name)),
            "{}",
            verb.name
        );
        assert!(
            VERBS.iter().all(|other| other.name != verb.name),
            "{} is a game's too",
            verb.name
        );
    }

    assert!(markdown.contains("What a tool of the editor can call"));
    assert!(definitions.contains("There in a tool of the editor alone."));
}
