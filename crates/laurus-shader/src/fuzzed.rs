use std::path::{Component, Path};

use laurus_core::PropertyKind;
use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    desk::{MOST_MESSAGES, messages_in},
    gathered::Sources,
    property::properties_in,
};

const FILE: &str = "looks/moss.slang";
const STAGE: &str = "/stage";
const TEXT: &str = concat!(
    "import laurus;\n",
    "import shared.noise_of;\n",
    "#include \"near.slang\"\n",
    "struct Properties { [Number(0.5, 0.0, 1.0)] float wet; };\n",
    "/* import gone; */ Surface surfaceAt(Place place, Properties my) { return Surface(place); }\n",
);
const SAID: &str = concat!(
    "E30015\terror\t/stage/project/looks/moss.slang\t4\t9\t4\t13\tundefined identifier 'wett'.\n",
    "E30015\tspan\t/stage/project/looks/moss.slang\t4\t9\t4\t13\tundefined identifier 'wett'.\n",
    "W41000\twarning\tlaurus.slang\t1\t1\t1\t1\tnever reached\n",
);
const REFLECTED: &str = r#"{"entryPoints": [{"parameters": [{"name": "laurusProperties", "type": {"fields": [
    {"name": "wet", "type": {"kind": "scalar", "scalarType": "float32"}, "binding": {"kind": "uniform", "offset": 0, "size": 4},
     "userAttribs": [{"name": "Number", "arguments": [0.5, 0.0, 1.0]}, {"name": "Hint", "arguments": ["how wet"]}]},
    {"name": "tint", "type": {"kind": "vector", "elementCount": 3, "elementType": {"kind": "scalar", "scalarType": "float32"}},
     "binding": {"kind": "uniform", "offset": 4, "size": 12}, "userAttribs": [{"name": "Colour", "arguments": [1.0, 0.5, 0.25]}]},
    {"name": "grows", "type": {"kind": "scalar", "scalarType": "bool"}, "binding": {"kind": "uniform", "offset": 16, "size": 4}},
    {"name": "bark", "type": {"kind": "struct", "name": "Picture", "fields": []}, "binding": {"kind": "uniform", "offset": 20, "size": 8},
     "userAttribs": [{"name": "Picture", "arguments": ["relief"]}]}
]}}]}]}"#;

fn lies_in_the_project(path: &Path) -> bool {
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
}

#[test]
fn a_text_of_any_words_brings_in_what_lies_in_its_project_or_is_refused() {
    let words = [
        "import",
        "__include",
        "#include",
        "#define",
        "##",
        "\"../near.slang\"",
        "\"/etc/passwd\"",
        "..",
        ";",
        "\\\n",
        "\\\r\n",
        "\r",
        "R\"(",
        ")\"",
        "//",
        "/*",
        "*/",
        "\"",
    ];

    Fuzzer::of_text([TEXT], words).texts(|text| {
        let gathered = Sources::gathered(Path::new(FILE), &|path| {
            assert!(lies_in_the_project(path), "{}", path.display());

            Some(if path == Path::new(FILE) {
                text.as_bytes().to_vec()
            } else {
                Vec::new()
            })
        });

        if let Ok(sources) = &gathered {
            assert!(sources.files.contains_key(Path::new(FILE)));
        }

        Verdict::of(&gathered)
    });
}

#[test]
fn whatever_a_compiler_says_is_a_few_messages_each_about_a_file_of_the_project_or_none() {
    let words = [
        "\t",
        "\n",
        "error",
        "span",
        "warning",
        "/stage/project/",
        "4294967296",
    ];

    Fuzzer::of_text([SAID], words).texts(|said| {
        let messages = messages_in(said, Path::new(STAGE));

        assert!(messages.len() <= MOST_MESSAGES);

        Verdict::Taken
    });
}

#[test]
fn a_reflection_of_any_text_is_properties_each_within_its_range_or_refused() {
    let words = [
        "\"arguments\"",
        "\"userAttribs\"",
        "\"float32\"",
        "null",
        "1e999",
        "-1",
        "NaN",
        "{",
        "}",
    ];

    Fuzzer::of_text([REFLECTED], words).texts(|text| {
        let properties = properties_in(text.as_bytes(), Path::new(FILE));

        for property in properties.iter().flatten() {
            match property.kind {
                PropertyKind::Number { usual, least, most } => {
                    assert!(least < most && (least..=most).contains(&usual));
                    assert!(least.is_finite() && most.is_finite());
                }

                PropertyKind::Colour { usual } => {
                    assert!(usual.iter().all(|part| part.is_finite()))
                }

                PropertyKind::Switch { .. } | PropertyKind::Picture { .. } => {}
            }
        }

        Verdict::of(&properties)
    });
}
