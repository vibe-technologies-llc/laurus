use std::{fs, path::PathBuf, thread, time::Duration};

use laurus_fuzz::Scratch;
use laurus_runtime::{Opened, Roots};
use laurus_script::offered::Hint;

use super::{Imported, goes_from, hint_at};
use crate::scripts::{
    Scripts,
    slang::{outline::Surface, tokens_in},
    told::Goes,
};

const WET: &str = "import laurus;

struct Properties
{
    float wet;
    float3 tint;
};

static const float DEEP = 2.0, SHALLOW = 0.5;
typedef float3 Tinted;

struct Stone
{
    float2 number;

    float half() { return number.x * 0.5; }
};

float mix(float one) { return one; }
float mix(float one, float two, float three) { return one; }

Surface surfaceAt(Place place, Properties my)
{
    float here = my.wet * DEEP;
    Stone stone;

    for (int i = 0; i < 4; i++)
    {
        float here = float(i);

        here += mix(here);
    }

    Tinted last = my.tint * here + stone.half();

    return Surface(place);
}
";

const MOST_WAITS: usize = 1000;

fn caret(marked: &str) -> (String, usize) {
    let at = marked.find('|').expect("a caret");

    (marked.replacen('|', "", 1), at)
}

fn hinted_in(marked: &str, imported: &[Imported]) -> Option<Hint> {
    let (text, at) = caret(marked);

    hint_at(&text, &tokens_in(&text), at, imported)
}

fn hinted(within: &str) -> Option<(String, Vec<String>, usize)> {
    let marked = format!("{WET}\nvoid more()\n{{\n    {within}\n}}\n");

    hinted_in(&marked, &[]).map(|hint| (hint.name, hint.takes, hint.argument))
}

fn said(name: &str, takes: &[&str], argument: usize) -> Option<(String, Vec<String>, usize)> {
    Some((
        name.to_owned(),
        takes.iter().map(|taken| (*taken).to_owned()).collect(),
        argument,
    ))
}

fn gone_in(marked: &str, imported: &[Imported]) -> Option<Goes> {
    let (text, at) = caret(marked);

    goes_from(&text, &tokens_in(&text), at, imported)
}

fn lands_on(before: &str, caret_after: &str, found: &str) {
    let at =
        WET.find(before).expect("what the caret is in") + before.find(caret_after).expect("a word");
    let goes = goes_from(WET, &tokens_in(WET), at, &[]);
    let from = WET.find(found).expect("what is gone to");

    let Some(Goes::Within(span)) = goes else {
        panic!("{before}: {goes:?}");
    };

    assert!(
        span.start >= from && span.end <= from + found.len(),
        "{before}: {:?} at {} and not in {found:?}",
        &WET[span.clone()],
        span.start
    );
}

#[test]
fn a_function_of_the_file_is_hinted_with_the_argument_the_caret_is_at() {
    assert_eq!(hinted("mix(|"), said("mix", &["float one"], 0));

    let hint = hinted_in(
        "float3 bent(float3 at, float by) { return at; }\nvoid f() { bent(a, | }",
        &[],
    )
    .expect("a hint");

    assert_eq!(hint.argument, 1);
    assert_eq!(hint.gives.as_deref(), Some("float3"));
}

#[test]
fn of_overloads_the_first_with_room_for_the_argument_is_hinted() {
    let three = ["float one", "float two", "float three"];

    assert_eq!(hinted("mix(a|)"), said("mix", &["float one"], 0));
    assert_eq!(hinted("mix(a, |)"), said("mix", &three, 1));
    assert_eq!(hinted("mix(a, b, |"), said("mix", &three, 2));
}

#[test]
fn one_of_the_table_is_hinted_where_its_signature_is_written() {
    let grained = ["float3 at", "uint octaves", "float width"];

    assert_eq!(hinted("grained(at, |"), said("grained", &grained, 1));
    assert_eq!(hinted("place.set(|"), said("set", &["uint number"], 0));
    assert_eq!(
        hinted("lerp(a, b, |"),
        said("lerp", &["from", "to", "share"], 2)
    );
    assert_eq!(
        hinted("[Number(0.5, |"),
        said("Number", &["usual", "least", "most"], 1)
    );
    assert_eq!(hinted("set(|"), None);
    assert_eq!(hinted("Surface(|"), None);
}

#[test]
fn in_nested_calls_the_one_around_the_caret_is_hinted() {
    let rough = ["float3 at", "uint octaves"];

    assert_eq!(hinted("noise(rough(at, |"), said("rough", &rough, 1));
    assert_eq!(hinted("rough(noise(at), |"), said("rough", &rough, 1));
    assert_eq!(
        hinted("rough(noise(|), 2)"),
        said("noise", &["float3 at"], 0)
    );
}

#[test]
fn a_comma_within_brackets_does_not_count() {
    let rough = ["float3 at", "uint octaves"];

    assert_eq!(hinted("rough(float3(1, 2, 3)|"), said("rough", &rough, 0));
    assert_eq!(hinted("rough(stops[1, 2], |"), said("rough", &rough, 1));
    assert_eq!(hinted("rough({ 1, 2 }, |"), said("rough", &rough, 1));
}

#[test]
fn nothing_is_hinted_in_a_comment_or_a_string() {
    for within in [
        "// noise(|",
        "/* noise(| */",
        "noise(/* a | */ at)",
        "noise(\"a|\")",
        "noise(\"a|",
        "/* noise(|",
        "// noise(\n    float a = |",
    ] {
        assert_eq!(hinted(within), None, "{within}");
    }

    assert!(hinted("noise(/* a */ |").is_some());
}

#[test]
fn nothing_is_hinted_outside_a_call() {
    for within in ["noise(at)|", "float a = |", "if (a, |", "noise(at); |", "|"] {
        assert_eq!(hinted(within), None, "{within}");
    }

    assert_eq!(hinted_in("float mix(float one, |float two) {}", &[]), None);
    assert_eq!(hinted_in("|", &[]), None);
}

#[test]
fn a_method_of_the_properties_is_hinted_through_them() {
    let hint = hinted_in(
        "struct Properties { float by(float share) { return share; } };\n\
         Surface surfaceAt(Place place, Properties my) { my.by(| }",
        &[],
    )
    .expect("a hint");

    assert_eq!(hint.takes, ["float share"]);
}

#[test]
fn a_local_is_gone_to_and_the_nearer_one_hides_the_farther() {
    lands_on("here += mix", "here", "float here = float(i)");
    lands_on("my.tint * here", "here", "float here = my.wet");
    lands_on("float(i)", "i", "int i = 0");
    lands_on("stone.half()", "stone", "Stone stone");
}

#[test]
fn every_name_of_a_declaration_is_a_local() {
    for marked in [
        "void f() { float a = 1, b = 2; |b; }",
        "void f() { float a[2] = { 1, 2 }, b; |b; }",
        "void f() { float a = max(1, 2), b = a; |b; }",
    ] {
        let (text, at) = caret(marked);
        let declared = text.find(", b").expect("a second name") + 2;

        assert_eq!(
            goes_from(&text, &tokens_in(&text), at, &[]),
            Some(Goes::Within(declared..declared + 1)),
            "{marked}"
        );
    }
}

#[test]
fn a_parameter_is_gone_to() {
    lands_on("Surface(place)", "place", "Place place");
    lands_on("my.wet * DEEP", "my", "Properties my");
    lands_on("return one; }\nfloat mix", "one", "float one)");
}

#[test]
fn a_function_is_gone_to_by_how_many_it_is_called_with() {
    lands_on("mix(here)", "mix", "float mix(float one)");

    let goes = gone_in(
        "float a(float x) { return x; }\nfloat a(float x, float y) { return x; }\nvoid f() { |a(1, 2); }",
        &[],
    );

    assert_eq!(goes, Some(Goes::Within(37..38)));
}

#[test]
fn a_struct_a_constant_and_a_typedef_are_gone_to() {
    lands_on("Stone stone;", "Stone", "struct Stone");
    lands_on("Properties my", "Properties", "struct Properties");
    lands_on("my.wet * DEEP", "DEEP", "DEEP = 2.0");
    lands_on("SHALLOW", "SHALLOW", "SHALLOW = 0.5");
    lands_on("Tinted last", "Tinted", "float3 Tinted");
    lands_on("number.x * 0.5", "number", "float2 number");
}

#[test]
fn a_field_is_gone_to_through_the_properties() {
    lands_on("my.wet * DEEP", "wet", "float wet");
    lands_on("my.tint *", "tint", "float3 tint");

    assert_eq!(
        gone_in(
            "void f(Surface s) { s.|wet; }\nstruct Properties { float wet; };",
            &[]
        ),
        None
    );
}

#[test]
fn a_name_nobody_defines_and_one_of_the_engine_go_nowhere() {
    for marked in [
        "void f() { |nothing(); }",
        "void f() { float a = |nothing; }",
        "void f() { |noise(a); }",
        "void f(|Place place) {}",
        "void f() { |return; }",
        "// |f\nvoid f() {}",
        "void f() { \"|f\"; }",
        "void f() { { float a = 1; } |a; }",
        "",
    ] {
        let marked = if marked.is_empty() { "|" } else { marked };

        assert_eq!(gone_in(marked, &[]), None, "{marked}");
    }
}

#[test]
fn what_cannot_be_made_out_is_left_out_without_harm() {
    let deep = format!(
        "{}{}",
        "struct a { ".repeat(5000),
        "void f() {".repeat(5000)
    );
    let open = "a a(".repeat(20_000);

    for text in [
        deep.as_str(),
        open.as_str(),
        "}}}}))))]]]]>>>>",
        "struct",
        "typedef;",
    ] {
        Surface::of(text);
        hint_at(text, &tokens_in(text), text.len(), &[]);
        goes_from(text, &tokens_in(text), text.len(), &[]);
    }
}

struct Project {
    scratch: Scratch,
    scripts: Scripts,
}

impl Project {
    fn of(files: &[(&str, &str)]) -> Self {
        let scratch = Scratch::named("laurus-imports");

        scratch.write("project.toml", b"laurus = \"project\"\nversion = 1\n");

        for (name, text) in files {
            let folder = scratch.folder().join(name);

            fs::create_dir_all(folder.parent().expect("a folder")).expect("a folder");
            scratch.write(name, text.as_bytes());
        }

        let mut scripts = Scripts::default();

        scripts
            .opens(&scratch.folder().join(files[0].0))
            .expect("a tab");

        Self { scratch, scripts }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.scratch.folder().join(name)
    }

    fn reaches(&mut self, count: usize) -> Vec<Imported> {
        let folder = self.scratch.folder().to_path_buf();
        let opened = Opened::at(&folder).ok();

        let roots = Roots::of(&folder.join("scene.toml"), opened.as_ref(), &folder);

        for _ in 0..MOST_WAITS {
            self.scripts.gathers(Some(roots.clone()), 0.0);

            if self.scripts.reached.imported.len() == count {
                break;
            }

            thread::sleep(Duration::from_millis(5));
        }

        for _ in 0..3 {
            thread::sleep(Duration::from_millis(5));
            self.scripts.gathers(Some(roots.clone()), 0.0);
        }

        assert_eq!(self.scripts.reached.imported.len(), count);
        self.scripts.reached.imported.clone()
    }

    fn lands(&self, goes: Option<Goes>, file: &str, word: &str) {
        let Some(Goes::At { path, span }) = goes else {
            panic!("{word}: {goes:?}");
        };
        let text = fs::read_to_string(&path).expect("the file");

        assert_eq!(path, self.path(file));
        assert_eq!(&text[span], word);
    }
}

#[test]
fn what_is_imported_is_hinted_and_gone_to_and_so_is_what_that_imports() {
    let main = "import laurus;\nimport shared.noise_of;\n\nvoid f() { warped(1, 2); deep(3); }\n";
    let mut project = Project::of(&[
        ("materials/a.slang", main),
        (
            "shared/noise-of.slang",
            "#include \"deep.slang\"\nfloat warped(float at, float by) { return at; }\n",
        ),
        (
            "shared/deep.slang",
            "static const float FAR = 1;\nstruct Bent { float by; };\nfloat deep(float at) { return at; }\n",
        ),
    ]);

    let imported = project.reaches(2);
    let at = |word: &str| main.find(word).expect("a word");
    let goes = |offset| goes_from(main, &tokens_in(main), offset, &imported);

    project.lands(goes(at("warped")), "shared/noise-of.slang", "warped");
    project.lands(goes(at("deep")), "shared/deep.slang", "deep");

    let hint = hint_at(main, &tokens_in(main), at("2)"), &imported).expect("a hint");

    assert_eq!(hint.takes, ["float at", "float by"]);
    assert_eq!(hint.says, "A function of shared/noise-of.slang");

    project.lands(
        gone_in("void f() { |Bent b; }", &imported),
        "shared/deep.slang",
        "Bent",
    );
    project.lands(
        gone_in("void f() { float a = |FAR; }", &imported),
        "shared/deep.slang",
        "FAR",
    );
}

#[test]
fn a_ring_of_imports_ends() {
    let mut project = Project::of(&[
        ("a.slang", "import b;\nfloat one() { return two(); }\n"),
        ("b.slang", "import c;\nfloat two() { return 2; }\n"),
        (
            "c.slang",
            "import a;\nimport b;\nfloat three() { return 3; }\n",
        ),
    ]);

    let imported = project.reaches(2);

    project.lands(
        gone_in("void f() { |three(); }", &imported),
        "c.slang",
        "three",
    );
}

#[test]
fn a_name_of_the_file_hides_one_imported_and_one_imported_nearer_one_farther() {
    let main = "import near;\nfloat own() { return 1; }\nvoid f() { own(); both(); }\n";
    let mut project = Project::of(&[
        ("main.slang", main),
        (
            "near.slang",
            "import far;\nfloat own() { return 2; }\nfloat both() { return 2; }\n",
        ),
        ("far.slang", "float both() { return 3; }\n"),
    ]);

    let imported = project.reaches(2);
    let goes = |word: &str| {
        let at = main.rfind(word).expect("a word");

        goes_from(main, &tokens_in(main), at, &imported)
    };

    assert!(matches!(goes("own"), Some(Goes::Within(_))));

    project.lands(goes("both"), "near.slang", "both");
}

#[test]
fn an_open_tabs_text_is_read_before_the_disks() {
    let mut project = Project::of(&[
        ("main.slang", "import near;\n"),
        ("near.slang", "float old() { return 1; }\n"),
    ]);

    let near = project.path("near.slang");

    project.scripts.opens(&near).expect("a tab");

    if let Some(tab) = project.scripts.front_mut() {
        tab.text = "float fresh() { return 1; }\n".to_owned();
        tab.changed_from(String::new(), 0, 0.0, false);
    }

    project.scripts.front = 0;

    let imported = project.reaches(1);

    assert_eq!(&*imported[0].surface.text, "float fresh() { return 1; }\n");
}
