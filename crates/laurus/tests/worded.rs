use std::{fs, process::Output};

use crate::scratch::{PROGRAM, Scratch};

const PROJECT: &str = "laurus = \"project\"\nversion = 2\nname = \"Stall\"\n";
const HEAD: &str = "laurus = \"words\"\nversion = 1\n";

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
