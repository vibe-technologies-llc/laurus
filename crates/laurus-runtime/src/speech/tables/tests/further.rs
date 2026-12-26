use std::{fs, path::Path, time::Duration};

use super::{
    super::{super::tests::Scratch, WordTables},
    PROJECT, a_sample,
};
use crate::{
    error::Error, game::Game, reading::reads_the_game, scenario::Scenario, stage::Folders,
};

const HEAD: &str = "laurus = \"scene\"\nversion = 1\n";
const EYES: &str = "\n[entities.eyes]\nplace.at = [0.0, 1.7, 5.0]\nview = {}\n";
const ASKED_FOR: &str = "[a]\npart = \"Part\"\nlane = \"Lane\"\nstory = \"Story\"\nscript = \"Script\"\nnothing = \"Nothing\"\n\n[b.dotted]\none = \"One\"\n\n[engine]\nmine = \"Mine\"\n";
const SHOWN: &str = "
# what stands on the screen

[entities.title]
panel = { stands = \"top\" }
words = { says = \"The market\", size = 44.0 } # as large as it gets

[entities.banner]
name = \"Banner\"
panel = { stands = \"bottom\" }
words.says = \"The market\"

[entities.asks]
panel = { stands = \"left\" }
words = { says = \"Use {braces}, {choose} or {{click}} <well> {coins}\", given = \"coins = 3\" }

[entities.name]
panel = { stands = \"right\", wide = 400.0 }
words = {}
field = { hint = \"What is your name?\" }
button = {}

[entities.leave]
panel = { stands = \"middle\", wide = 90.0, high = 90.0, called = \"Leave the market\" }
button = {}

[entities.price]
panel = { stands = \"top-left\" }
words.says = \"120\"
";

fn a_scene(scratch: &Scratch, file: &str, says: &str) {
    scratch.says(file, &format!("{HEAD}{says}"));
}

fn a_stall(named: &str) -> Scratch {
    let scratch = Scratch::new(named);

    scratch.says("project.toml", PROJECT);
    scratch.table("words/en.toml", "# kept\ntitle = \"Fruit\"\n");

    scratch
}

fn read(scratch: &Scratch, file: &str) -> String {
    fs::read_to_string(scratch.0.join(file)).expect("a file")
}

fn shown(scene: &Path) -> Vec<String> {
    let nowhere = scene.parent().expect("a folder").join("nowhere");
    let folders = Folders {
        sources: nowhere.join("sources"),
        library: nowhere.join("library"),
        saves: nowhere.join("saves"),
        packs: nowhere.join("packs"),
        settings: nowhere.join("settings"),
        upscalers: nowhere,
    };
    let mut scenario = Scenario::open(scene, &folders, Game::default()).expect("a scene");

    scenario.advance(Duration::from_millis(100), &[]);

    let mut shown: Vec<String> = reads_the_game(&scenario.game.world, String::new())
        .parts
        .into_iter()
        .map(|part| {
            format!(
                "{:?} `{}` `{}` `{}` at {:?} of {:?}",
                part.is, part.name, part.says, part.described, part.at, part.size
            )
        })
        .collect();

    shown.sort();

    shown
}

fn unasked(folder: &Path) -> Vec<String> {
    WordTables::of(folder)
        .expect("tables")
        .looked_through()
        .expect("looked through")
        .unasked
        .into_iter()
        .map(|unasked| unasked.key)
        .collect()
}

#[test]
fn a_key_is_told_only_where_no_part_story_script_or_dotted_beginning_asks_for_it() {
    let scratch = Scratch::new("asked-by-nothing");

    scratch.says("project.toml", PROJECT);
    scratch.table("words/en.toml", ASKED_FOR);
    a_scene(
        &scratch,
        "scenes/first.toml",
        "\n[entities.sign]\npanel = {}\nwords = { key = \"a.part\" }\n\n[entities.turns]\nlane = { sets = \"words.key\", keys = '0 \"a.lane\"' }\n",
    );
    scratch.says(
        "talk.toml",
        "laurus = \"story\"\nversion = 1\nbegins = \"looks\"\n\n[nodes.looks]\nis = \"talk\"\nlines = [{ who = \"watchman\", key = \"a.story\" }]\n",
    );
    scratch.says(
        "asks.rhai",
        "fn begins() { let n = 1; words_of(\"a.script\"); words_of(\"b.dotted.\" + n); }\n",
    );

    assert_eq!(unasked(&scratch.0), ["a.nothing"]);
}

#[test]
fn a_key_the_project_says_its_code_asks_for_is_not_told_whole_or_by_its_beginning() {
    let scratch = Scratch::new("asked-by-code");
    let table = "[hud]\nscore = \"Score\"\nlives = \"Lives\"\n\n[quest]\nfirst = \"First\"\nsecond = \"Second\"\n";

    scratch.says("project.toml", PROJECT);
    scratch.table("words/en.toml", table);
    a_scene(&scratch, "scenes/first.toml", "");

    assert_eq!(
        unasked(&scratch.0),
        ["hud.lives", "hud.score", "quest.first", "quest.second"]
    );

    scratch.says(
        "project.toml",
        &format!("{PROJECT}keys_in_code = [\"hud.score\", \"quest.*\", \"hud\"]\n"),
    );

    assert_eq!(unasked(&scratch.0), ["hud.lives"]);
}

#[test]
fn a_letter_is_told_until_a_font_of_the_project_draws_it() {
    let scratch = a_stall("letters");
    let font = scratch.0.join("fonts/arabic.ttf");
    let unlettered = || {
        WordTables::of(&scratch.0)
            .expect("tables")
            .looked_through()
            .expect("looked through")
            .unlettered
    };

    scratch.table(
        "words/ar.toml",
        "title = \"السوق\"\nodd = \"<b> 字 {字}\"\n",
    );

    let without = unlettered();

    assert_eq!(
        without.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "no font draws the Arabic letters ا س ق ل و of `ar`, as in `title`",
            "no font draws the Han letters 字 of `ar`, as in `odd`",
        ]
    );
    assert_eq!(without[0].file, "words/ar.toml");

    fs::create_dir_all(font.parent().expect("a folder")).expect("a folder");
    fs::copy(a_sample("market/fonts/arabic.ttf"), &font).expect("a font");
    scratch.says(
        "project.toml",
        &format!("{PROJECT}fonts.arabic = \"fonts/arabic.ttf\"\n"),
    );

    let with: Vec<&str> = unlettered().iter().map(|one| one.script).collect();

    assert_eq!(with, ["Han"]);
}

#[test]
fn words_written_into_a_scene_are_gathered_and_it_shows_what_it_showed() {
    let scratch = a_stall("gathered");
    let scene = scratch.0.join("scenes/first.toml");

    a_scene(&scratch, "scenes/first.toml", &format!("{EYES}{SHOWN}"));
    scratch.says("turns.rhai", "fn told(what) { me.words.says = what; }\n");

    let before = shown(&scene);

    let gathered = WordTables::gathered(&scratch.0, Path::new("scenes")).expect("gathered");

    let moved: Vec<String> = gathered
        .moved
        .iter()
        .map(|moved| {
            format!(
                "{} {}.{} {}",
                moved.entity, moved.part, moved.said_in, moved.key
            )
        })
        .collect();
    let by_scripts: Vec<String> = gathered
        .by_scripts
        .iter()
        .map(ToString::to_string)
        .collect();
    let written = read(&scratch, "scenes/first.toml");
    let table = read(&scratch, "words/en.toml");

    assert_eq!(
        moved,
        [
            "asks words.says first.asks",
            "banner words.says first.banner",
            "leave panel.called first.leave",
            "name field.hint first.name",
            "title words.says first.banner",
        ]
    );
    assert!(gathered.left.is_empty());
    assert_eq!(
        by_scripts,
        ["turns.rhai writes words.says, which is not shown where a key has been set"]
    );
    assert!(
        written.contains("\n# what stands on the screen\n"),
        "{written}"
    );
    assert!(
        written.contains("words = { key = \"first.banner\", size = 44.0 } # as large as it gets\n"),
        "{written}"
    );
    assert!(written.contains("words.says = \"120\"\n"), "{written}");
    assert!(table.contains("# kept\ntitle = \"Fruit\"\n"), "{table}");
    assert!(
        before.iter().any(|part| part.contains("The market")),
        "{before:?}"
    );
    assert!(
        before
            .iter()
            .any(|part| part.contains("or {click} <well> {coins}")),
        "{before:?}"
    );
    assert_eq!(shown(&scene), before);

    let again = WordTables::gathered(&scratch.0, Path::new("scenes")).expect("gathered");

    assert!(again.moved.is_empty());
    assert_eq!(read(&scratch, "scenes/first.toml"), written);
    assert_eq!(read(&scratch, "words/en.toml"), table);
}

#[test]
fn words_another_scene_writes_over_are_left_until_both_are_gathered() {
    let scratch = a_stall("written-over");

    a_scene(
        &scratch,
        "card.toml",
        "\n[entities.card]\npanel = {}\nwords.says = \"Card\"\n",
    );
    a_scene(
        &scratch,
        "scenes/first.toml",
        "\n[entities.placed]\nfrom = \"card.toml\"\n\n[entities.\"placed/card\"]\nwords.says = \"Other\"\n",
    );

    let alone = WordTables::gathered(&scratch.0, Path::new("card.toml")).expect("gathered");

    assert!(alone.moved.is_empty());
    assert_eq!(
        alone
            .left
            .iter()
            .map(|left| (left.entity.as_str(), left.by.as_str()))
            .collect::<Vec<_>>(),
        [("card", "scenes/first.toml")]
    );

    let both = WordTables::gathered(&scratch.0, &scratch.0).expect("gathered");

    assert_eq!(
        both.moved
            .iter()
            .map(|moved| moved.key.as_str())
            .collect::<Vec<_>>(),
        ["card.card", "first.card"]
    );
    assert!(both.left.is_empty());
}

#[test]
fn what_is_no_scene_is_not_gathered_from() {
    let scratch = a_stall("no-scene");

    assert!(matches!(
        WordTables::gathered(&scratch.0, Path::new("words/en.toml")),
        Err(Error::NotASceneToGather { .. })
    ));
    assert!(matches!(
        WordTables::gathered(&scratch.0, Path::new("gone.toml")),
        Err(Error::NoSuchFile { .. })
    ));
}

#[test]
fn a_project_with_no_table_is_given_one_in_its_own_language_by_what_is_gathered() {
    let scratch = Scratch::new("first-table");

    scratch.says("project.toml", &PROJECT.replace("\"en\"", "\"pl\""));
    a_scene(
        &scratch,
        "scenes/first.toml",
        "\n[entities.title]\npanel = {}\nwords.says = \"Targ\"\n",
    );

    let gathered = WordTables::gathered(&scratch.0, &scratch.0).expect("gathered");

    assert_eq!(gathered.moved.len(), 1);
    assert_eq!(gathered.moved[0].table, "words/pl.toml");
    assert_eq!(
        read(&scratch, "words/pl.toml"),
        "laurus = \"words\"\nversion = 1\n\n[first]\ntitle = \"Targ\"\n"
    );
}
