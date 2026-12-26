use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use laurus_core::{PictureOf, PropertyKind, SharedKind};
use laurus_fuzz::Scratch;
use laurus_shader::{Desk, Error, Sources, Unheld, Vocabulary, WorkedOut, worked_out};

use crate::scratch;

const VOCABULARY: Vocabulary<'static> = Vocabulary {
    module: include_str!("../../laurus-render/shaders/vocabulary/laurus.slang"),
    worked: include_str!("../../laurus-render/shaders/vocabulary/worked.slang"),
};
const PLAIN: &str = "import laurus;

struct Properties
{
};

Surface surfaceAt(Place place, Properties my)
{
    return Surface(place);
}
";

fn of(text: &str) -> Sources {
    let text = text.to_owned();

    Sources::gathered(Path::new("looks/one.slang"), &move |path| {
        (path == Path::new("looks/one.slang")).then(|| text.clone().into_bytes())
    })
    .expect("sources that bring nothing in")
}

fn worked(text: &str) -> Result<WorkedOut, Error> {
    let scratch = scratch();
    let worked = worked_out(&Desk::new(VOCABULARY, scratch.folder()), &of(text));

    assert_eq!(
        fs::read_dir(scratch.folder())
            .expect("the scratch folder")
            .count(),
        0
    );

    worked
}

fn declaring(properties: &str) -> String {
    PLAIN.replace("{\n};", &format!("{{\n{properties}\n}};"))
}

#[test]
fn a_text_is_worked_out_with_what_it_declares_in_the_order_it_does() {
    let text = declaring(
        "[Number(0.4, 0.0, 2.0)] [Hint(\"How wet\")] float wet;
         [Colour(0.1, 0.2, 0.3)] float3 tint;
         [Picture(\"relief\")] Picture bumps;
         [Switch(1)] bool isOn;",
    );

    let worked = worked(&text).expect("a text that works out");
    let told: Vec<_> = worked
        .properties
        .iter()
        .map(|property| {
            (
                property.name.as_str(),
                property.word,
                property.hint.as_str(),
                property.kind,
            )
        })
        .collect();

    assert_eq!(
        told,
        [
            (
                "wet",
                0,
                "How wet",
                PropertyKind::Number {
                    usual: 0.4,
                    least: 0.0,
                    most: 2.0
                }
            ),
            (
                "tint",
                1,
                "",
                PropertyKind::Colour {
                    usual: [0.1, 0.2, 0.3]
                }
            ),
            (
                "bumps",
                4,
                "",
                PropertyKind::Picture {
                    of: PictureOf::Relief
                }
            ),
            ("isOn", 6, "", PropertyKind::Switch { usual: true }),
        ]
    );
    assert!(worked.warnings.is_empty());
}

#[test]
fn what_is_wrong_is_said_with_the_line_and_the_column_it_is_at() {
    let Err(Error::DoesNotWorkOut { messages, .. }) =
        worked(&PLAIN.replace("return Surface(place);", "return Surface(place) + my.gone;"))
    else {
        panic!("a text that does not work out");
    };
    let at = messages[0].at.as_ref().expect("a place");

    assert_eq!(
        (at.file.as_path(), at.line),
        (Path::new("looks/one.slang"), 9)
    );
    assert_eq!(
        messages[0].to_string(),
        "looks/one.slang:9:32: 'gone' is not a member of 'Properties'."
    );
}

#[test]
fn a_text_without_its_function_or_its_properties_is_told_so() {
    assert!(matches!(
        worked("struct Properties {};"),
        Err(Error::WorksOutNoSurface { .. })
    ));
    assert!(matches!(
        worked("Surface surfaceAt(Place place) { return Surface(place); }"),
        Err(Error::DeclaresNoProperties { .. })
    ));
}

#[test]
fn a_property_of_a_kind_that_is_not_held_is_refused_by_its_name() {
    for (declared, why) in [
        ("int one;", Unheld::Kind),
        ("float2 one;", Unheld::Kind),
        ("[Colour(1, 1, 1)] float one;", Unheld::Saying),
        ("[Picture(\"smell\")] Picture one;", Unheld::Saying),
        ("[Number(3, 0, 1)] float one;", Unheld::Range),
        ("[Shared(\"wet\")] Picture one;", Unheld::Sharing),
        ("[Shared(\"\")] float one;", Unheld::Sharing),
        (
            "[Shared(\"wet\")] [Number(0, 0, 1)] float one;",
            Unheld::Sharing,
        ),
    ] {
        let found = worked(&declaring(declared));

        assert!(
            matches!(&found, Err(Error::PropertyNotHeld { name, why: found, .. }) if name == "one" && *found == why),
            "{declared}: {found:?}"
        );
    }
}

#[test]
fn a_value_the_project_shares_is_asked_for_by_its_name_and_one_it_has_not_is_told_at_its_line() {
    let text = declaring(
        "[Shared(\"rain\")] float wet;
         [Shared(\"forest/team\")] float3 tint;
         float own;",
    );

    let properties = worked(&text).expect("a text that works out").properties;
    let shared: Vec<Option<&str>> = properties
        .iter()
        .map(|property| property.shared.as_deref())
        .collect();

    assert_eq!(shared, [Some("rain"), Some("forest/team"), None]);

    let sources = of(&text);
    let told = |team: Option<SharedKind>| {
        sources
            .shares_what_there_is(&properties, &|name| match name {
                "rain" => Some(SharedKind::Number),
                _ => team,
            })
            .err()
            .map(|error| error.messages()[0].to_string())
    };

    assert_eq!(told(Some(SharedKind::Colour)), None);
    assert_eq!(
        told(None).as_deref(),
        Some("looks/one.slang:6:1: the project shares no value called forest/team")
    );
    assert_eq!(
        told(Some(SharedKind::Switch)).as_deref(),
        Some("looks/one.slang:6:1: the value forest/team is a switch, and is read as a colour")
    );
}

#[test]
fn a_compiler_that_is_not_there_is_told_apart_from_a_text_that_is_wrong() {
    let scratch = scratch();
    let desk = Desk {
        compiler: Path::new("no-such-compiler"),
        ..Desk::new(VOCABULARY, scratch.folder())
    };

    assert!(matches!(
        worked_out(&desk, &of(PLAIN)),
        Err(Error::CompilerMissing)
    ));
}

fn compiler_that(does: &str) -> (Scratch, PathBuf) {
    let folder = scratch();
    let path = folder.write("slangc", format!("#!/bin/sh\n{does}\n").as_bytes());

    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("one that runs");

    (folder, path)
}

#[test]
fn a_compile_that_read_what_lies_outside_the_project_is_refused() {
    let (_held, compiler) = compiler_that(
        "printf 'worked.spv: worked.slang /a\\\\ secret\\nworked.spv: laurus.slang\\n' > worked.d",
    );
    let scratch = scratch();

    let desk = Desk {
        compiler: &compiler,
        ..Desk::new(VOCABULARY, scratch.folder())
    };

    assert!(matches!(
        worked_out(&desk, &of(PLAIN)),
        Err(Error::ReadsWhatIsElsewhere { read, .. }) if read == Path::new("/a secret")
    ));
}

#[test]
fn a_compile_that_does_not_end_is_stopped() {
    let (_held, compiler) = compiler_that("while true; do :; done");
    let scratch = scratch();

    let desk = Desk {
        compiler: &compiler,
        longest: Duration::from_millis(200),
        ..Desk::new(VOCABULARY, scratch.folder())
    };
    let begun = Instant::now();

    assert!(matches!(
        worked_out(&desk, &of(PLAIN)),
        Err(Error::CompiledTooLong { .. })
    ));
    assert!(begun.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_compiler_that_never_stops_talking_is_not_listened_to_for_ever() {
    let (_held, compiler) = compiler_that("while echo wrong; do :; done");
    let scratch = scratch();

    let desk = Desk {
        compiler: &compiler,
        longest: Duration::from_secs(3),
        ..Desk::new(VOCABULARY, scratch.folder())
    };

    assert!(matches!(
        worked_out(&desk, &of(PLAIN)),
        Err(Error::DoesNotWorkOut { .. } | Error::CompiledTooLong { .. })
    ));
}
