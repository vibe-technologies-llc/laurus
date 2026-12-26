use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use laurus_runtime::{MOST_BYTES_OF_A_TOOL, MOST_TOOLS, Opened, OwnTools, Unusable, Uses};
use laurus_script::{Asked, Edits, Said, Thrown};

use crate::staging::Scratch;

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Tested\"\nopens = \"yard.toml\"\n";
const YARD: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.post]\n";
const RING: &str = "use \"helps/turns.rhai\";

fn tool() { #{ name: \"Ring\", says: \"Sets them out.\" } }

fn runs(given) { print(turned()); }
";
const TURNS: &str = "fn turned() { 1 }\n";

struct Heard(Vec<String>);

impl Edits for Heard {
    fn does(&mut self, _: Asked) -> Result<Said, Thrown> {
        Ok(Said::Nothing)
    }

    fn prints(&mut self, line: &str) {
        self.0.push(line.to_owned());
    }

    fn warns(&mut self, _: &str) {}

    fn is_stopped(&self) -> bool {
        false
    }
}

fn a_project(scratch: &Scratch, files: &[(&str, &str)]) -> Opened {
    let folder = scratch.path("project");

    for (file, text) in [("project.toml", PROJECT), ("yard.toml", YARD)]
        .iter()
        .chain(files)
    {
        writes(&folder, file, text);
    }

    Opened::at(&folder).expect("a project")
}

fn writes(folder: &Path, file: &str, text: &str) {
    let path: PathBuf = folder.join(file);

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, text).expect("a file");
}

fn called(name: &str) -> String {
    format!("fn tool() {{ #{{ name: \"{name}\" }} }}\nfn runs(given) {{}}\n")
}

fn names(tools: &OwnTools) -> Vec<(&str, Option<&str>)> {
    tools
        .all
        .iter()
        .map(|found| {
            let name = found.is.as_ref().ok().map(|tool| tool.about.name.as_str());

            (found.file.as_str(), name)
        })
        .collect()
}

#[test]
fn the_scripts_right_in_the_folder_of_tools_are_tools_and_reach_what_they_use() {
    let scratch = Scratch::with_a_scene();
    let opened = a_project(
        &scratch,
        &[
            ("tools/ring.rhai", RING),
            ("tools/helps/turns.rhai", TURNS),
            ("tools/notes.txt", "ring"),
            ("ring.rhai", &called("Another")),
        ],
    );

    let tools = OwnTools::of(&opened, &scratch.path("sources"));

    assert_eq!(names(&tools), [("tools/ring.rhai", Some("Ring"))]);
    assert!(tools.named("ring").is_some());
    assert!(tools.named("Another").is_none());

    let (went, heard) = tools
        .named("Ring")
        .expect("the tool")
        .runs(BTreeMap::new(), Heard(Vec::new()));

    went.expect("it ran");

    assert_eq!(heard.0, ["1"]);
}

#[test]
fn tools_are_as_read_until_one_or_what_it_uses_is_written_renamed_or_gone() {
    let scratch = Scratch::with_a_scene();
    let opened = a_project(
        &scratch,
        &[("tools/ring.rhai", RING), ("tools/helps/turns.rhai", TURNS)],
    );

    let read = || OwnTools::of(&opened, &scratch.path("sources"));
    let folder = &opened.folder;

    let tools = read();

    assert!(tools.are_as_read());

    writes(folder, "tools/helps/turns.rhai", "fn turned() { 12 }\n");

    assert!(!tools.are_as_read());

    let tools = read();

    fs::rename(
        folder.join("tools/ring.rhai"),
        folder.join("tools/round.rhai"),
    )
    .expect("a file renamed");

    assert!(!tools.are_as_read());

    let tools = read();

    assert_eq!(names(&tools), [("tools/round.rhai", Some("Ring"))]);

    fs::remove_file(folder.join("tools/helps/turns.rhai")).expect("a file gone");

    assert!(!tools.are_as_read());

    let tools = read();

    assert_eq!(names(&tools), [("tools/round.rhai", None)]);
    assert!(tools.are_as_read());

    writes(folder, "tools/helps/turns.rhai", TURNS);

    assert!(!tools.are_as_read());
}

#[test]
fn of_tools_of_one_name_the_first_by_its_path_holds_and_the_other_is_told() {
    let scratch = Scratch::with_a_scene();
    let opened = a_project(
        &scratch,
        &[
            ("tools/b.rhai", &called("ring")),
            ("tools/a.rhai", &called("Ring")),
            ("tools/c.rhai", "fn tool() {"),
        ],
    );

    let tools = OwnTools::of(&opened, &scratch.path("sources"));

    assert_eq!(
        names(&tools),
        [
            ("tools/a.rhai", Some("Ring")),
            ("tools/b.rhai", None),
            ("tools/c.rhai", None)
        ]
    );
    assert!(matches!(
        &tools.all[1].is,
        Err(Unusable::CalledAsAnother { name, first }) if name == "ring" && first == "tools/a.rhai"
    ));
    assert_eq!(
        tools.named("RING").map(|tool| tool.file()),
        Some("tools/a.rhai")
    );
}

#[test]
fn a_project_has_so_many_tools_and_none_past_so_many_bytes() {
    let scratch = Scratch::with_a_scene();
    let opened = a_project(&scratch, &[]);

    for at in 0..=MOST_TOOLS {
        writes(
            &opened.folder,
            &format!("tools/t{at:03}.rhai"),
            &called(&format!("t{at}")),
        );
    }

    let long = " ".repeat(usize::try_from(MOST_BYTES_OF_A_TOOL).expect("a length") + 1);

    writes(&opened.folder, "tools/a.rhai", &long);

    let tools = OwnTools::of(&opened, &scratch.path("sources"));

    assert_eq!(tools.usable().count(), MOST_TOOLS);
    assert!(matches!(
        tools.all.first().expect("the long one").is,
        Err(Unusable::TooLarge { .. })
    ));
    assert!(matches!(
        tools.all.last().expect("the last").is,
        Err(Unusable::PastTheMost { most: MOST_TOOLS })
    ));
}

#[test]
fn the_check_of_a_project_reads_its_tools_and_says_where_one_is_none() {
    let scratch = Scratch::with_a_scene();
    let opened = a_project(
        &scratch,
        &[
            ("tools/a.rhai", &called("Ring")),
            ("tools/b.rhai", &called("Ring")),
            (
                "tools/c.rhai",
                "fn runs(given) {}\nfn tool() { #{ name: 3 } }\n",
            ),
            ("tools/d.rhai", "fn tool( {"),
            (
                "tools/e.rhai",
                "fn tool() { delete(\"post\"); }\nfn runs(given) {}\n",
            ),
        ],
    );

    let uses = Uses::of(&opened.folder, &scratch.folders()).expect("a check");
    let told: Vec<String> = uses
        .found
        .iter()
        .filter(|found| found.at.file.starts_with("tools/"))
        .inspect(|found| assert!(found.is.is_broken(), "{found}"))
        .map(ToString::to_string)
        .collect();

    assert_eq!(told.len(), 4, "{told:?}");

    for (said, (place, because)) in told.iter().zip([
        ("tools/b.rhai", "tools/a.rhai is called Ring too"),
        ("tools/c.rhai:2", "name of the tool has to be a text"),
        ("tools/d.rhai:1", "does not read"),
        ("tools/e.rhai:1", "nothing is edited yet"),
    ]) {
        assert!(said.contains(place), "{said}");
        assert!(said.contains(because), "{said}");
    }
}
