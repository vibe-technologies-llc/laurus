use std::{collections::BTreeMap, path::Path};

use super::{
    Began, Channel, KeyedJoint, KeyedPiece, LONGEST_CLIP, MOST_JOINTS_KEYED, MadeClip,
    file_of_a_made_clip, folder_of_the_clips_of, may_name_a_clip, name_of_a_made_clip,
};
use crate::{
    error::Error,
    header::undated,
    keys::{Keys, Unkeyed},
    value::Step,
};

pub const CHANGED: &str = r#"laurus = "clip"
version = 1
joins_over = 0.2
travels = "hips"
said_by_hand = 3

[from]
clip = "walk"
file = "models/other.glb"
begins = 0.1
ends = 1.0
pace = 1.5
mirrored = true

[pairs]
"arm a" = "arm b"

[joints.head]
adds = true
turn = """
0 0 0 0 in-out
0.4 10 -20 0
"""

[joints.hips]
place = "0 0 0.9 0 hold\n0.5 0 1 0"
size = "0 1 1 1"

[pieces."far hand"]
order = "0 -3\n0.5 12 hold"
shows = "0 \"open\"\n0.5 \"itself\""

[shapes]
smile = "0 0 in-out\n0.4 1\n0.8 -0.5 hold"
"jaw open" = "0 4"

[[marks]]
seconds = 0.25
tells = "step"

[[marks]]
seconds = 0.4
lasts = 0.1
entered = "never"
"#;

fn refused(text: &str) -> Error {
    MadeClip::read(&format!("laurus = \"clip\"\nversion = 1\n{text}")).expect_err("a refusal")
}

#[test]
fn a_clip_changed_by_hand_is_read_and_written_as_the_same() {
    let clip = MadeClip::read(CHANGED).expect("a clip");
    let again = MadeClip::read(&clip.written()).expect("the same clip");

    assert_eq!(again, clip);
    assert_eq!(again.written(), clip.written());
    assert!(clip.written().contains("said_by_hand = 3"));

    let taken = clip.taken().expect("what it is made from");

    assert_eq!((taken.clip.as_str(), taken.pace), ("walk", 1.5));
    assert!(taken.mirrored);
    assert!(clip.joints["head"].adds);
    assert_eq!(clip.joints["head"].turn.count(), 2);
    assert_eq!(clip.marks[1].entered, "never");
}

#[test]
fn what_is_as_it_would_be_anyway_is_not_written() {
    let from = MadeClip::from_a_clip("walk").written();
    let nothing = MadeClip::from_nothing(2.0).written();

    assert_eq!(
        from,
        "laurus = \"clip\"\nversion = 1\n\n[from]\nclip = \"walk\"\n"
    );
    assert_eq!(nothing, "laurus = \"clip\"\nversion = 1\n\nlasts = 2.0\n");
    assert_eq!(
        MadeClip::read(&nothing).expect("a clip").origin,
        Began::Nothing { lasts: 2.0 }
    );
}

#[test]
fn a_clip_that_says_what_it_cannot_is_refused_with_why() {
    let wrong = |text: &str| match refused(text) {
        Error::SaysWrong { key, .. } => key,
        other => panic!("{other}"),
    };

    assert_eq!(wrong(""), "lasts");
    assert_eq!(wrong("lasts = 0"), "lasts");
    assert_eq!(wrong(&format!("lasts = {}", LONGEST_CLIP * 2.0)), "lasts");
    assert_eq!(wrong("lasts = 1\n[from]\nclip = \"walk\""), "lasts");
    assert_eq!(wrong("[from]\npace = 1"), "clip");
    assert_eq!(wrong("[from]\nclip = \"walk\"\npace = 0"), "pace");
    assert_eq!(wrong("[from]\nclip = \"walk\"\nbegins = nan"), "begins");
    assert_eq!(
        wrong("[from]\nclip = \"walk\"\nbegins = 2\nends = 1"),
        "ends"
    );
    assert_eq!(wrong("lasts = 1\nmarks = 3"), "marks");
    assert_eq!(wrong("lasts = 1\njoints.head = 3"), "joints");

    assert!(matches!(
        refused("[from]\nclip = \"walk\"\nfile = \"../fox.glb\""),
        Error::LeadsOut { .. }
    ));

    let unkeyed = |text: &str| match refused(text) {
        Error::JointUnkeyed {
            joint,
            channel,
            why,
        } => (joint, channel, why),
        other => panic!("{other}"),
    };

    assert_eq!(
        unkeyed("lasts = 1\njoints.head.turn = \"0 1\""),
        ("head".to_owned(), "turn", Unkeyed::NotThree)
    );
    assert_eq!(
        unkeyed("lasts = 1\njoints.head.size = \"0 1 0 1\""),
        ("head".to_owned(), "size", Unkeyed::OutOfRange { line: 1 })
    );
    assert_eq!(
        unkeyed("lasts = 1\njoints.head.place = \"0 1 0 1\\n0 1 1 1\"").2,
        Unkeyed::NotAfter { line: 2 }
    );
}

#[test]
fn a_clip_of_a_newer_laurus_is_refused_and_one_of_another_kind_is_none() {
    let newer = MadeClip::read("laurus = \"clip\"\nversion = 2\nlasts = 1");
    let another = MadeClip::read("laurus = \"scene\"\nversion = 1");

    assert!(matches!(
        newer,
        Err(Error::FromTheFuture {
            kind: "clip",
            held: 2,
            known: 1
        })
    ));
    assert!(matches!(another, Err(Error::NotOfItsKind { kind: "clip" })));
}

#[test]
fn an_older_clip_is_stepped_up_before_it_is_read() {
    const LASTED: Step = |mut table| {
        if let Some(lasted) = table.remove("lasted") {
            table.insert("lasts".to_owned(), lasted);
        }

        table
    };

    let says = undated(
        "laurus = \"clip\"\nversion = 1\nlasted = 2.0",
        "clip",
        &[LASTED],
    )
    .expect("a clip stepped up");

    assert_eq!(says["lasts"].as_float(), Some(2.0));
}

#[test]
fn a_clip_lies_in_a_folder_called_after_its_model_and_is_called_after_its_file() {
    assert_eq!(folder_of_the_clips_of("models/fox.glb"), "models/fox.clips");
    assert_eq!(folder_of_the_clips_of("fox.v2.gltf"), "fox.v2.clips");
    assert_eq!(folder_of_the_clips_of("a.b/fox"), "a.b/fox.clips");

    let file = file_of_a_made_clip("models/fox.glb", "leap high");

    assert_eq!(file, "models/fox.clips/leap high.toml");
    assert_eq!(name_of_a_made_clip(Path::new(&file)), Some("leap high"));

    for none in ["models/fox/leap.toml", ".clips/leap.toml", "a.clips/x.png"] {
        assert_eq!(name_of_a_made_clip(Path::new(none)), None, "{none}");
    }

    for name in ["", ".leap", " leap", "a/b", "a\\b", "a:b", "a\nb"] {
        assert!(!may_name_a_clip(name), "{name}");
    }
}

#[test]
fn a_joint_without_keys_says_so() {
    let mut keyed = KeyedJoint::default();

    assert!(keyed.has_no_keys());

    *keyed.keys_mut(Channel::Size) = Keys::read("0 1 1 1").expect("a key");

    assert!(!keyed.has_no_keys());
}

#[test]
fn a_clip_from_before_there_were_pieces_reads_and_is_written_as_it_was() {
    let of_a_model = MadeClip {
        pieces: BTreeMap::new(),
        ..MadeClip::read(CHANGED).expect("a clip")
    };

    let written = of_a_model.written();

    assert!(!written.contains("pieces"));
    assert_eq!(MadeClip::read(&written).expect("the same clip"), of_a_model);
}

#[test]
fn what_a_piece_is_swapped_for_is_a_whole_order_or_the_name_of_a_picture() {
    let clip = MadeClip::read(CHANGED).expect("a clip");
    let hand = &clip.pieces["far hand"];

    assert_eq!(
        hand.order.iter().map(|key| key.at).collect::<Vec<_>>(),
        [0.0, 0.5]
    );
    assert!(!hand.has_no_keys() && KeyedPiece::default().has_no_keys());

    let unkeyed = |text: &str| match refused(&format!("lasts = 1\npieces.hand.{text}")) {
        Error::PieceUnkeyed {
            piece,
            swapped,
            why,
        } if piece == "hand" => (swapped, why),
        other => panic!("{other}"),
    };

    for order in ["0 1\\n0.5 1.5", "0 1\\n0.5 1001", "0 1\\n0.5 -1001"] {
        assert_eq!(
            unkeyed(&format!("order = \"{order}\"")),
            ("order", Unkeyed::NotAnOrder { line: 2 }),
            "{order}"
        );
    }

    assert_eq!(
        unkeyed("order = '0 \"open\"'"),
        ("order", Unkeyed::NotAnOrder { line: 1 })
    );
    assert_eq!(
        unkeyed("shows = '0 3'"),
        ("shows", Unkeyed::NotAPicture { line: 1 })
    );
    assert_eq!(
        unkeyed("shows = '0 \"\"'"),
        ("shows", Unkeyed::NotAPicture { line: 1 })
    );
    assert!(matches!(
        refused("lasts = 1\npieces = 3"),
        Error::SaysWrong { key: "pieces", .. }
    ));

    let crowd: String = (0..=64)
        .map(|piece| format!("pieces.p{piece}.order = \"0 1\"\n"))
        .collect();

    assert!(matches!(
        refused(&format!("lasts = 1\n{crowd}")),
        Error::SaysWrong { key: "pieces", .. }
    ));
}

#[test]
fn a_shape_is_keyed_by_one_weight_a_moment_and_written_as_the_same() {
    let clip = MadeClip::read(CHANGED).expect("a clip");

    let again = MadeClip::read(&clip.written()).expect("the same clip");

    assert_eq!(clip.shapes["smile"].count(), 3);
    assert_eq!(again.shapes, clip.shapes);
}

#[test]
fn what_a_shape_cannot_be_keyed_by_is_refused_and_names_the_shape() {
    let unkeyed = |text: &str| match refused(&format!("lasts = 1\nshapes.smile = {text}")) {
        Error::ShapeUnkeyed { shape, why } if shape == "smile" => why,
        other => panic!("{other}"),
    };

    assert_eq!(unkeyed("'0 4.5'"), Unkeyed::NotAWeight { line: 1 });
    assert_eq!(unkeyed("'0 1 1 1'"), Unkeyed::NotAWeight { line: 1 });
    assert_eq!(unkeyed("'0 true'"), Unkeyed::NotAWeight { line: 1 });
    assert_eq!(unkeyed("'0 inf'"), Unkeyed::OutOfRange { line: 1 });
    assert!(matches!(
        refused("lasts = 1\nshapes.smile = 1"),
        Error::ShapeNotKeys { shape } if shape == "smile"
    ));
    assert!(matches!(
        refused("lasts = 1\nshapes = 3"),
        Error::SaysWrong { key: "shapes", .. }
    ));

    let crowd: String = (0..=MOST_JOINTS_KEYED)
        .map(|shape| format!("shapes.s{shape} = \"0 1\"\n"))
        .collect();

    assert!(matches!(
        refused(&format!("lasts = 1\n{crowd}")),
        Error::SaysWrong { key: "shapes", .. }
    ));
}

#[test]
fn a_clip_from_before_there_were_shapes_reads_and_is_written_as_it_was_to_the_byte() {
    let before =
        "laurus = \"clip\"\nversion = 1\n\nlasts = 2.0\n\n[joints.head]\nturn = \"0 0 0 0\\n\"\n";

    let written = MadeClip::read(before).expect("a clip").written();

    assert!(!written.contains("shapes"));
    assert_eq!(
        MadeClip::read(&written).expect("the same").written(),
        written
    );
}
