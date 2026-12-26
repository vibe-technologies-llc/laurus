use std::{fs, process::Output};

use crate::scratch::{PROGRAM, Scratch};

const PROJECT: &str = "laurus = \"project\"\nversion = 2\nname = \"Stall\"\n";
const HEAD: &str = "laurus = \"words\"\nversion = 1\n";
const SCENE: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.title]\npanel = {}\nwords.says = \"The market\" # over all\n";
const ASKS_FOR_ALL_THREE: &str =
    "fn begins() { words_of(\"leave\"); words_of(\"hello\"); words_of(\"coins\"); }\n";

impl Scratch {
    fn words(&self, args: &[&str]) -> Output {
        self.program(PROGRAM)
            .arg("words")
            .args(args)
            .output()
            .expect("laurus")
    }

    fn table(&self, language: &str, says: &str) {
        fs::create_dir_all(self.0.join("stall/words")).expect("a folder");
        fs::write(self.0.join("stall/project.toml"), PROJECT).expect("a project");
        fs::write(
            self.0.join(format!("stall/words/{language}.toml")),
            format!("{HEAD}{says}"),
        )
        .expect("a table");
    }
}

fn printed(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_table_that_lacks_a_key_a_form_or_a_value_is_told_and_fails_until_it_is_translated() {
    let scratch = Scratch::made();

    scratch.table(
        "en",
        "leave = \"Leave\"\nhello = \"Hello, {who}!\"\ncoins = { one = \"{n} coin\", other = \"{n} coins\" }\n",
    );
    scratch.table(
        "pl",
        "hello = \"Witaj!\"\ncoins = { one = \"{n} moneta\", few = \"{n} monety\", other = \"{n} monety\" }\n",
    );
    fs::write(scratch.0.join("stall/asks.rhai"), ASKS_FOR_ALL_THREE).expect("a script");

    let looked = scratch.words(&["stall"]);

    assert!(!looked.status.success());
    assert_eq!(
        printed(&looked).lines().collect::<Vec<_>>(),
        [
            "words/pl.toml: `coins` in `pl` has no form called many, which that language counts by",
            "words/pl.toml: `hello` in `pl` leaves out the value `who`, which it names in `en`",
            "words/pl.toml: `leave` is said in `en` and not in `pl`",
        ]
    );

    assert!(scratch.words(&["stall", "--out", "told"]).status.success());

    let file = scratch.0.join("told/pl.po");
    let told = fs::read_to_string(&file).expect("translations");
    let translated = told
        .replace("\"Witaj!\"", "\"Witaj, {who}!\"")
        .replace("msgstr[2] \"\"", "msgstr[2] \"{n} monet\"")
        .replace(
            "msgid \"Leave\"\nmsgstr \"\"",
            "msgid \"Leave\"\nmsgstr \"Wyjd\u{17a}\"",
        );

    fs::write(&file, &translated).expect("translations");

    assert!(
        scratch
            .words(&["stall", "--in", "told/pl.po"])
            .status
            .success()
    );
    assert_eq!(
        fs::read_to_string(scratch.0.join("stall/words/pl.toml")).expect("a table"),
        format!(
            "{HEAD}hello = \"Witaj, {{who}}!\"\ncoins = {{ one = \"{{n}} moneta\", few = \"{{n}} monety\", other = \"{{n}} monety\", many = \"{{n}} monet\" }}\nleave = \"Wyjd\u{17a}\"\n"
        )
    );

    let looked = scratch.words(&["stall"]);

    assert!(looked.status.success(), "{}", printed(&looked));
    assert_eq!(printed(&looked), "nothing is lacking in en, pl\n");

    fs::write(&file, translated.replace("{who}", "{")).expect("translations");

    let brought = scratch.words(&["stall", "--in", "told"]);

    assert!(!brought.status.success());
    assert!(String::from_utf8_lossy(&brought.stderr).contains("`hello` has a brace"));
}

#[test]
fn a_key_nothing_asks_for_is_told_and_words_written_in_a_scene_are_gathered_once() {
    let scratch = Scratch::made();
    let read = |file: &str| fs::read_to_string(scratch.0.join(file)).expect("a file");

    scratch.table("en", "leave = \"Leave\"\n");
    fs::write(scratch.0.join("stall/first.toml"), SCENE).expect("a scene");

    let looked = scratch.words(&["stall"]);

    assert!(looked.status.success(), "{}", printed(&looked));
    assert_eq!(
        printed(&looked),
        "words/en.toml: nothing asks for `leave`\nnothing is lacking in en\n"
    );

    let gathered = scratch.words(&["stall", "--gather", "first.toml"]);

    assert!(gathered.status.success(), "{}", printed(&gathered));
    assert_eq!(
        printed(&gathered),
        "first.toml: words.says of `title` is `first.title` of words/en.toml\n"
    );
    assert_eq!(
        read("stall/first.toml"),
        SCENE.replace("says = \"The market\"", "key = \"first.title\"")
    );
    assert!(
        read("stall/words/en.toml").contains("title = \"The market\""),
        "{}",
        read("stall/words/en.toml")
    );

    let again = scratch.words(&["stall", "--gather", "first.toml"]);

    assert!(again.status.success(), "{}", printed(&again));
    assert_eq!(
        printed(&again),
        "there are no words to gather in first.toml\n"
    );
}
