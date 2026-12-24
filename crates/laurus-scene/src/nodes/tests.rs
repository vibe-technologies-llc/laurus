use std::collections::BTreeSet;

use glam::{Vec2, Vec3};

pub const GROUPED: &str = r#"laurus = "material"
version = 1

[nodes.end]
is = "end"
surface = "surface"

[nodes.surface]
is = "surface"
colour = "bark.rings"
metal = "wet"
normal = "wood.normal"
glow = "own"

[nodes.wet]
is = "switch"
usual = false

[nodes.wood]
is = "picture"
file = "wood.png"
holds = "relief"
where = "laid"

[nodes.laid]
is = "sides"
of = "world"
repeats = 2.0

[nodes.own]
is = "code"
takes = ["a: number", "tone: colour"]
gives = "colour"
a = 0.5
tone = [1.0, 0.5, 0.0]
text = """
float3 lit = tone * a;

return lit;"""

[nodes.bark]
is = "group"
scale = 8.0
hint = "Rings of a trunk"

[nodes.bark.nodes.scale]
is = "takes"

[nodes.bark.nodes.near]
is = "cells"
scale = "scale"

[nodes.bark.nodes.bands]
is = "ramp"
value = "near.edge"
stops = [[0.0, 0.1, 0.05, 0.02], [0.4, 0.4, 0.3, 0.2]]
eased = true

[nodes.bark.nodes.rings]
is = "gives"
of = "colour"
value = "bands"
"#;

use super::{
    As, Carries, Copied, FILE, Fault, HOLDS, Lent, Met, Misread, Node, Nodes, NotDone, OF, OFFERED,
    Said, Seen, Sort, USUAL, VALUE, WAY, What, Wire, is_held, seen_by_hand, sorts::Holds,
};
use crate::{
    error::{Error, Result},
    id::Id,
    material::{MaterialFile, resolved},
    value::Value,
};

const HEAD: &str = "laurus = \"material\"\nversion = 1\n";
pub const MOSSY: &str = r#"laurus = "material"
version = 1

[nodes.end]
is = "end"
lies = [600.0, 0.0]
surface = "laid"

[nodes.laid]
is = "layer"
over = "moss"
share = "grown"
under = "rock"

[nodes.moss]
is = "surface"
colour = "green"
roughness = 0.95

[nodes.rock]
colour = [0.2, 0.19, 0.17]
is = "surface"
normal = "bumps"

[nodes.green]
hint = "What colour the moss is"
is = "colour"
usual = [0.05, 0.11, 0.015]

[nodes.grown]
is = "remap"
value = "tufts"
from_least = 0.4
from_most = 0.6

[nodes.tufts]
detail = 5.0
is = "noise"
scale = 6.0

[nodes.bumps]
deep = 0.02
height = "tufts"
is = "relief"
"#;

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn wire(text: &str) -> Wire {
    Wire::read(text).expect("a wire")
}

fn nodes_of(text: &str) -> Nodes {
    MaterialFile::read(text)
        .expect("a material")
        .nodes()
        .expect("nodes")
        .clone()
}

fn mossy() -> Nodes {
    nodes_of(MOSSY)
}

fn told(nodes: &Nodes, told_as: As) -> String {
    nodes.told(told_as).expect("a text").text
}

fn read(says: &str) -> Result<MaterialFile> {
    MaterialFile::read(&format!("{HEAD}\n{says}"))
}

#[test]
fn a_material_made_of_nodes_is_written_as_it_was_read() {
    let file = MaterialFile::read(MOSSY).expect("a material");
    let written = file.written();

    assert_eq!(MaterialFile::read(&written).expect("again"), file);
    assert_eq!(
        MaterialFile::read(&written).expect("again").written(),
        written
    );
    assert_eq!(written.lines().count(), MOSSY.lines().count());
    assert!(written.contains("[nodes.moss]\ncolour = \"green\"\nis = \"surface\""));
}

#[test]
fn the_same_graph_gives_the_same_text_with_a_line_a_node_called_as_it_is() {
    let mut moved = mossy();

    for (at, node) in moved.each.values_mut().enumerate() {
        node.lies = Some([at as f64, 7.0]);
    }

    let text = told(&mossy(), As::Read);

    assert_eq!(told(&moved, As::Read), text);
    assert_eq!(told(&moved, As::Worn), told(&mossy(), As::Worn));
    assert_eq!(
        text,
        "import laurus;

struct Properties
{
    [Colour(0.05, 0.11, 0.015)]
    [Hint(\"What colour the moss is\")]
    float3 green;
};

float bumpsRises(Place place, Properties my)
{
    float tufts = grained(place.own() * 6.0, 5, place.metresAcross() * 6.0);
    return tufts;
}

Surface surfaceAt(Place place, Properties my)
{
    float3 bumps = place.raisedBy(bumpsRises(place, my), bumpsRises(place.stepped(0), my), bumpsRises(place.stepped(1), my), 0.02);
    Surface rock = surfaced(float3(0.2, 0.19, 0.17), 0.0, 0.6, 0.04, 1.0, bumps, float3(1.0) * 0.0);
    Surface moss = surfaced(my.green, 0.0, 0.95, 0.04, 1.0, place.normal, float3(1.0) * 0.0);
    float tufts = grained(place.own() * 6.0, 5, place.metresAcross() * 6.0);
    float grown = remapped(tufts, float2(0.4, 0.6), float2(0.0, 1.0), true);
    Surface laid = layered(rock, moss, grown);

    return laid;
}
"
    );
}

#[test]
fn a_surface_says_its_holes_and_what_goes_through_it_only_where_it_has_any() {
    let mut leafy = mossy();

    let says = |nodes: &mut Nodes, socket: &str, number: f64| {
        nodes
            .each
            .get_mut(&id("moss"))
            .expect("moss")
            .says
            .insert(socket.to_owned(), number.into());
    };

    says(&mut leafy, "opacity", 1.0);
    says(&mut leafy, "lets_through", 0.0);

    assert_eq!(told(&leafy, As::Read), told(&mossy(), As::Read));

    says(&mut leafy, "lets_through", 0.4);
    leafy
        .joins(&wire("tufts"), (&id("moss"), "opacity"))
        .expect("it joins");

    let text = told(&leafy, As::Read);

    assert!(text.contains("    moss.alpha = tufts;\n"), "{text}");
    assert!(text.contains("    moss.letsThrough = 0.4;\n"), "{text}");
    assert!(!text.contains("rock.alpha"), "{text}");
}

#[test]
fn a_surface_says_its_sheen_only_where_it_has_one() {
    let mut woolly = mossy();

    let says = |nodes: &mut Nodes, socket: &str, said: Said| {
        nodes
            .each
            .get_mut(&id("moss"))
            .expect("moss")
            .says
            .insert(socket.to_owned(), said);
    };

    says(&mut woolly, "sheen_roughness", 0.8.into());
    says(&mut woolly, "sheen", [0.0; 3].into());

    assert_eq!(told(&woolly, As::Read), told(&mossy(), As::Read));

    says(&mut woolly, "sheen", [0.2, 0.4, 0.1].into());

    let text = told(&woolly, As::Read);

    assert!(
        text.contains("    moss.sheen = float3(0.2, 0.4, 0.1);\n"),
        "{text}"
    );
    assert!(text.contains("    moss.sheenRoughness = 0.8;\n"), "{text}");
    assert!(!text.contains("rock.sheen"), "{text}");
}

#[test]
fn a_surface_says_how_light_seeps_only_where_some_does() {
    let mut milky = mossy();

    let says = |nodes: &mut Nodes, socket: &str, said: Said| {
        nodes
            .each
            .get_mut(&id("moss"))
            .expect("moss")
            .says
            .insert(socket.to_owned(), said);
    };

    says(&mut milky, "seeps_millimetres", [3.0, 2.0, 1.0].into());
    says(&mut milky, "seeps_forward", 0.5.into());
    says(&mut milky, "seeps", 0.0.into());

    assert_eq!(told(&milky, As::Read), told(&mossy(), As::Read));

    says(&mut milky, "seeps", 0.75.into());

    let text = told(&milky, As::Read);

    for line in [
        "    moss.seeps = 0.75;\n",
        "    moss.seepsMillimetres = float3(3.0, 2.0, 1.0);\n",
        "    moss.seepsForward = 0.5;\n",
    ] {
        assert!(text.contains(line), "{text}");
    }

    assert!(!text.contains("rock.seeps"), "{text}");
}

#[test]
fn a_surface_says_its_coat_and_its_grain_only_where_it_has_them() {
    let mut polished = mossy();

    let says = |nodes: &mut Nodes, socket: &str, said: Said| {
        nodes
            .each
            .get_mut(&id("moss"))
            .expect("moss")
            .says
            .insert(socket.to_owned(), said);
    };

    says(&mut polished, "coat_roughness", 0.25.into());
    says(&mut polished, "coat", 0.0.into());
    says(&mut polished, "grain_turned", 45.0.into());

    assert_eq!(told(&polished, As::Read), told(&mossy(), As::Read));

    says(&mut polished, "coat", 0.75.into());
    says(&mut polished, "grain", 0.5.into());

    let text = told(&polished, As::Read);

    for line in [
        "    moss.coat = 0.75;\n",
        "    moss.coatRoughness = 0.25;\n",
        "    moss.coatNormal = place.normal;\n",
        "    moss.grain = 0.5;\n",
        "    moss.grainAlong = place.alongTurned(45.0);\n",
    ] {
        assert!(text.contains(line), "{text}");
    }

    assert!(!text.contains("rock.coat") && !text.contains("rock.grain"));
}

#[test]
fn a_number_changed_is_a_value_changed_and_no_other_text_and_a_wire_changed_is_another() {
    let mut brighter = mossy();
    let mut wired = mossy();

    brighter
        .each
        .get_mut(&id("moss"))
        .expect("moss")
        .says
        .insert("roughness".to_owned(), 0.1.into());
    brighter
        .each
        .get_mut(&id("rock"))
        .expect("rock")
        .says
        .insert("metal".to_owned(), 1.0.into());
    brighter
        .each
        .get_mut(&id("green"))
        .expect("green")
        .says
        .insert(USUAL.to_owned(), [1.0, 0.0, 0.0].into());
    wired
        .joins(&wire("tufts"), (&id("moss"), "roughness"))
        .expect("it joins");

    let [before, brighter, wired] =
        [mossy(), brighter, wired].map(|nodes| nodes.told(As::Worn).expect("a text"));

    assert_eq!(before.text, brighter.text);
    assert_ne!(before.values, brighter.values);
    assert_eq!(brighter.values["green"], Value::Three([1.0, 0.0, 0.0]));
    assert_ne!(before.text, wired.text);
}

#[test]
fn a_line_of_the_text_is_known_by_the_node_it_comes_from() {
    let told = mossy().told(As::Worn).expect("a text");
    let lines: Vec<(Option<&Id>, &str)> = told
        .text
        .lines()
        .enumerate()
        .map(|(at, line)| (told.node_at(at as u32 + 1), line))
        .collect();

    for (of, line) in lines {
        let line = line.trim();

        if line.starts_with("Surface moss =") {
            assert_eq!(of, Some(&id("moss")));
        } else if line.starts_with("float3 green") || line.contains("What colour") {
            assert_eq!(of, Some(&id("green")));
        } else if line.starts_with("float bumpsRises") {
            assert_eq!(of, Some(&id("bumps")));
        } else if line == "import laurus;" {
            assert_eq!(of, None);
        }
    }
}

#[test]
fn a_group_and_lines_of_ones_own_are_told_as_one_text() {
    let nodes = nodes_of(GROUPED);
    let told = nodes.told(As::Read).expect("a text");

    assert_eq!(nodes.faults(), []);
    assert_eq!(
        MaterialFile::read(&MaterialFile::read(GROUPED).expect("one").written())
            .expect("again")
            .nodes(),
        Some(&nodes)
    );
    assert_eq!(told.values["wood"], Value::Text("wood.png".to_owned()));
    assert_eq!(
        told.text,
        "import laurus;

struct Properties
{
    [Switch(0)]
    bool wet;

    [Picture(\"relief\")]
    Picture wood;
};

float3 ownWorks(Place place, float a, float3 tone)
{
    float3 lit = tone * a;

    return lit;
}

Surface surfaceAt(Place place, Properties my)
{
    float3 bark_near = celled(place.own() * 8.0);
    float3 bark_bands = ramped(bark_near.y, true, float4[2](float4(0.0, float3(0.1, 0.05, 0.02)), float4(0.4, float3(0.4, 0.3, 0.2))));
    Sides laid = place.ofTheWorld(2.0);
    float3 wood = laid.leaned(place, my.wood, 1.0);
    float3 own = ownWorks(place, 0.5, float3(1.0, 0.5, 0.0));
    Surface surface = surfaced(bark_bands, (my.wet ? 1.0 : 0.0), 0.6, 0.04, 1.0, wood, own * 0.0);

    return surface;
}
"
    );
}

const RAINED_ON: &str = "laurus = \"material\"
version = 1
[nodes.rain]
is = \"shared\"
reads = \"rain\"
[nodes.team]
is = \"shared\"
of = \"colour\"
reads = \"forest/team\"
[nodes.surface]
is = \"surface\"
colour = \"team\"
roughness = \"rain\"
[nodes.end]
is = \"end\"
surface = \"surface\"
";

#[test]
fn a_shared_value_is_declared_by_its_name_alone_and_one_not_said_is_a_fault() {
    let nodes = nodes_of(RAINED_ON);
    let worn = nodes.told(As::Worn).expect("a text");
    let read = told(&nodes, As::Read);

    assert_eq!(nodes.faults(), []);
    assert!(worn.values.keys().all(|name| is_held(name)), "{worn:?}");
    assert!(worn.text.contains(
        "    [Shared(\"rain\")]\n    float _held_rain;\n\n    [Shared(\"forest/team\")]\n    float3 _held_team;"
    ));
    assert!(read.contains("surfaced(my.team, 0.0, my.rain,"), "{read}");
    assert_eq!(seen(&nodes, "rain")[0], 0.75);
    assert!(seen_by_hand(&nodes, (&[], &wire("team")), vec![met()], &NoPictures).is_err());

    let unsaid = nodes_of(&RAINED_ON.replace("reads = \"rain\"\n", ""));

    assert_eq!(
        unsaid.faults(),
        [Fault {
            at: Some(id("rain")),
            what: What::ReadsNoValue
        }]
    );
    assert_eq!(unsaid.told(As::Worn).unwrap_err(), unsaid.faults()[0]);
    assert!(read_wrongly("reads = \"rain\"", "reads = \"../rain\""));
}

fn read_wrongly(says: &str, instead: &str) -> bool {
    matches!(
        MaterialFile::read(&RAINED_ON.replace(says, instead)),
        Err(Error::NodeSaysWrong {
            why: Misread::IsNoSharedName,
            ..
        })
    )
}

#[test]
fn a_ring_a_missing_node_and_a_wrong_wire_are_told_at_their_node_and_make_no_text() {
    let faulty = |says: &str| {
        let nodes = nodes_of(&format!("{HEAD}\n{says}"));
        let faults = nodes.faults();

        assert!(nodes.told(As::Worn).is_err(), "{says}");

        faults
            .into_iter()
            .map(|fault| (fault.at.map(|at| at.to_string()), fault.what))
            .collect::<Vec<_>>()
    };
    let end = "[nodes.end]\nis = \"end\"\nsurface = \"one\"\n[nodes.one]\nis = \"surface\"\n";

    assert_eq!(
        faulty("[nodes.one]\nis = \"surface\"\n"),
        [(None, What::HasNoEnd)]
    );
    assert_eq!(
        faulty(&format!("{end}colour = \"gone\"\n")),
        [(
            Some("one".to_owned()),
            What::NoSuchNode {
                socket: "colour".to_owned(),
                from: id("gone")
            }
        )]
    );
    assert_eq!(
        faulty(&format!(
            "{end}metal = \"two\"\n[nodes.two]\nis = \"colour\"\n"
        )),
        [(
            Some("one".to_owned()),
            What::DoesNotJoin {
                socket: "metal".to_owned(),
                gives: Carries::Colour,
                takes: Carries::Number
            }
        )]
    );
    assert_eq!(
        faulty(&format!(
            "{end}metal = \"two\"\n[nodes.two]\nis = \"reckon\"\na = \"three\"\n[nodes.three]\nis = \"shaped\"\na = \"two\"\n"
        )),
        [
            (Some("three".to_owned()), What::LeadsBackToItself),
            (Some("two".to_owned()), What::LeadsBackToItself)
        ]
    );
    assert_eq!(
        faulty(&format!(
            "{end}metal = \"two.high\"\n[nodes.two]\nis = \"noise\"\n"
        )),
        [(
            Some("one".to_owned()),
            What::NoSuchOutput {
                socket: "metal".to_owned(),
                wire: wire("two.high")
            }
        )]
    );
}

#[test]
fn what_no_node_can_say_is_refused_by_the_name_of_its_node_and_field() {
    for (says, node, field, why) in [
        ("[nodes.a]\nis = \"cloud\"", "a", "is", Misread::IsNoSort),
        ("[nodes.a]\nlies = [0.0, 0.0]", "a", "is", Misread::IsNoSort),
        ("[nodes.A]\nis = \"noise\"", "A", "", Misread::IsNoName),
        (
            "[nodes.a--b]\nis = \"noise\"",
            "a--b",
            "",
            Misread::IsNoName,
        ),
        ("[nodes]\na = 3", "a", "", Misread::IsNoTable),
        (
            "[nodes.a]\nis = \"noise\"\ndetail = 2.5",
            "a",
            "detail",
            Misread::IsOfAnotherKind,
        ),
        (
            "[nodes.a]\nis = \"noise\"\ndetail = 9",
            "a",
            "detail",
            Misread::IsOutOfRange,
        ),
        (
            "[nodes.a]\nis = \"noise\"\nscale = nan",
            "a",
            "scale",
            Misread::IsOutOfRange,
        ),
        (
            "[nodes.a]\nis = \"noise\"\nscale = [1.0, 2.0]",
            "a",
            "scale",
            Misread::IsOfAnotherKind,
        ),
        (
            "[nodes.a]\nis = \"noise\"\nsize = 2.0",
            "a",
            "size",
            Misread::HasNoSuchField,
        ),
        (
            "[nodes.a]\nis = \"code\"\ntakes = [\"text: number\"]",
            "a",
            "takes",
            Misread::IsTakenAlready,
        ),
        (
            "[nodes.a]\nis = \"ramp\"\nstops = []",
            "a",
            "stops",
            Misread::AreTooMany,
        ),
    ] {
        assert!(
            matches!(
                read(says),
                Err(Error::NodeSaysWrong { node: at, field: of, why: told })
                    if at == node && of == field && told == why
            ),
            "{says}: {:?}",
            read(says)
        );
    }

    assert!(matches!(read("nodes = 3"), Err(Error::NodesAreNoTable)));
}

fn deep(within: usize) -> String {
    let mut text = String::new();
    let mut path = "nodes.g".to_owned();

    for _ in 0..within {
        text += &format!("[{path}]\nis = \"group\"\n");
        path += ".nodes.g";
    }

    text
}

#[test]
fn groups_too_deep_and_nodes_too_many_are_refused() {
    let many: String = (0..=super::MOST_NODES)
        .map(|at| format!("[nodes.n{at}]\nis = \"tint\"\n"))
        .collect();

    assert!(read(&deep(super::DEEPEST_GROUP)).is_ok());
    assert!(matches!(
        read(&deep(super::DEEPEST_GROUP + 1)),
        Err(Error::NodeSaysWrong {
            why: Misread::AreTooDeep,
            ..
        })
    ));
    assert!(matches!(
        read(&many),
        Err(Error::NodeSaysWrong {
            why: Misread::AreTooMany,
            ..
        })
    ));
}

#[test]
fn a_long_row_of_nodes_is_told_and_one_too_long_is_refused_where_it_ends() {
    let row = |long: usize| {
        let mut nodes = Nodes::plain();

        let mut last = nodes
            .adds(Node::new(Sort::Number), "first")
            .expect("a node");

        for _ in 0..long {
            last = nodes
                .adds(
                    Node::new(Sort::Shaped).saying("a", Wire::first_of(last)),
                    "shaped",
                )
                .expect("a node");
        }

        nodes
            .joins(&Wire::first_of(last), (&id("surface"), "metal"))
            .expect("it joins");
        nodes.told(As::Worn)
    };

    assert!(row(80).is_ok());
    assert!(matches!(
        row(200).expect_err("too long").what,
        What::GoesOnTooLong { .. }
    ));
}

#[test]
fn a_material_made_after_one_of_nodes_sets_what_that_offers_anew() {
    let after = format!("{HEAD}after = \"mossy.toml\"\n\n[values]\ngreen = [0.5, 0.0, 0.0]\n");
    let of = |file: &str| {
        resolved(file, |file| {
            MaterialFile::read(if file == "mossy.toml" { MOSSY } else { &after })
        })
        .expect("a material")
    };

    let [own, after] = ["mossy.toml", "after.toml"].map(of);

    assert_eq!(own.material.code, "mossy.toml");
    assert_eq!(after.material.code, "mossy.toml");
    assert_eq!(own.by_nodes, after.by_nodes);
    assert_eq!(own.values["green"], Value::Three([0.05, 0.11, 0.015]));
    assert_eq!(after.values["green"], Value::Three([0.5, 0.0, 0.0]));
    assert_eq!(own.values.len(), after.values.len());
}

#[test]
fn a_picture_that_is_not_offered_is_no_property_anyone_can_name() {
    let wood = |offered: bool| {
        nodes_of(&format!(
            "{HEAD}\n[nodes.end]\nis = \"end\"\nsurface = \"look\"\n\n[nodes.look]\nis = \"surface\"\ncolour = \"wood\"\n\n[nodes.wood]\nis = \"picture\"\nfile = \"wood.png\"\noffered = {offered}\n"
        ))
    };
    let names = |nodes: &Nodes, told_as| {
        let told = nodes.told(told_as).expect("a text");

        told.values
            .into_keys()
            .filter(|name| name.ends_with("wood"))
            .collect::<Vec<_>>()
    };

    let [offered, kept] = [true, false].map(wood);

    assert_eq!(names(&offered, As::Worn), ["wood"]);
    assert_eq!(offered.offered_as("wood"), Some(vec![id("wood")]));
    assert_eq!(names(&kept, As::Worn), ["_held_wood"]);
    assert!(is_held("_held_wood") && !is_held("wood"));
    assert_eq!(kept.offered_as("wood"), None);
    assert_eq!(names(&kept, As::Read), ["wood"]);
}

#[test]
fn a_node_offered_within_a_group_is_found_by_the_name_it_is_offered_by() {
    let mut nodes = mossy();

    let group = nodes
        .groups(&BTreeSet::from([id("green")]))
        .expect("a group");
    let told = nodes.told(As::Worn).expect("a text");
    let named = told
        .values
        .keys()
        .find(|name| name.ends_with("green"))
        .expect("it is offered still");

    assert_eq!(nodes.offered_as(named), Some(vec![group, id("green")]));
}

#[test]
fn a_wire_names_what_it_comes_out_of_only_past_the_first() {
    let nodes = nodes_of(GROUPED);

    assert_eq!(nodes.wire_from(&id("wood"), "normal").to_string(), "wood");
    assert_eq!(
        nodes.wire_from(&id("wood"), "picture").to_string(),
        "wood.picture"
    );
    assert_eq!(
        nodes.wire_from(&id("bark"), "rings").to_string(),
        "bark.rings"
    );
}

#[test]
fn code_said_in_the_same_file_counts_and_the_nodes_are_kept_aside() {
    let text = MOSSY.replacen("\n\n", "\n\ncode = \"moss.slang\"\n\n", 1);
    let file = MaterialFile::read(&text).expect("a material");

    let taken_over = resolved("a", |_| Ok::<_, Error>(file.clone())).expect("a material");

    assert!(!file.is_of_its_nodes());
    assert_eq!(taken_over.material.code, "moss.slang");
    assert_eq!(taken_over.by_nodes, None);
    assert_eq!(file.nodes(), Some(&mossy()));
}

#[test]
fn a_node_changed_elsewhere_is_taken_beside_one_changed_here() {
    let before = MaterialFile::read(MOSSY).expect("a material");
    let changed = |changes: &dyn Fn(&mut Nodes)| {
        let mut file = before.clone();
        let mut nodes = mossy();

        changes(&mut nodes);
        file.is_made_of(Some(nodes));
        file
    };
    let says = |nodes: &mut Nodes, node: &str, field: &str, said: Said| {
        nodes
            .each
            .get_mut(&id(node))
            .expect("a node")
            .says
            .insert(field.to_owned(), said);
    };

    let mine = changed(&|nodes| says(nodes, "tufts", "scale", 9.0.into()));
    let theirs = changed(&|nodes| {
        says(nodes, "tufts", "detail", 2.0.into());
        nodes.removes(&BTreeSet::from([id("green")]));
    });

    let both = mine.taking_what_changed(&before, &theirs);
    let nodes = both.nodes().expect("nodes");

    assert_eq!(nodes.each[&id("tufts")].number("scale"), 9.0);
    assert_eq!(nodes.each[&id("tufts")].number("detail"), 2.0);
    assert!(!nodes.each.contains_key(&id("green")));
    assert!(nodes.each[&id("moss")].wire("colour").is_none());
    assert_eq!(mine.taking_what_changed(&before, &before), mine);
}

#[test]
fn a_wire_that_would_lead_back_or_does_not_fit_is_not_made_and_one_that_widens_its_node_does() {
    let mut nodes = mossy();

    let reckon = nodes.adds(Node::new(Sort::Reckon), "sum").expect("a node");

    assert_eq!(
        nodes.joins(&wire("laid"), (&id("tufts"), "scale")),
        Err(NotDone::WouldLeadBack)
    );
    assert!(matches!(
        nodes.joins(&wire("green"), (&id("tufts"), "scale")),
        Err(NotDone::Wrong(What::DoesNotJoin { .. }))
    ));
    assert_eq!(nodes.joins(&wire("tufts"), (&reckon, "a")), Ok(()));
    assert_eq!(nodes.each[&reckon].text(OF), "number");
    assert_eq!(nodes.joins(&wire("green"), (&reckon, "b")), Ok(()));
    assert_eq!(nodes.each[&reckon].text(OF), "colour");
    assert_eq!(
        nodes.joins(&Wire::first_of(reckon.clone()), (&id("moss"), "colour")),
        Ok(())
    );
    assert_eq!(nodes.faults(), []);
    assert_eq!(
        nodes.socket_for(&wire("bumps"), &id("moss")).as_deref(),
        Some("normal")
    );
}

#[test]
fn nodes_grouped_look_as_before_and_ungrouped_are_as_before() {
    let alone = mossy();
    let mut nodes = alone.clone();
    let chosen = BTreeSet::from([id("tufts"), id("grown"), id("bumps")]);

    let group = nodes.groups(&chosen).expect("a group");
    let grouped = nodes.each[&group].clone();

    assert_eq!(nodes.faults(), []);
    assert_eq!(nodes.count(), alone.count() + 3);
    assert_eq!(grouped.sockets(), []);
    assert_eq!(grouped.outputs().len(), 2);

    let text = told(&nodes, As::Read);

    assert_eq!(text.replace("group_", ""), told(&alone, As::Read), "{text}");

    let out = nodes.ungroups(&group).expect("they are out");

    assert_eq!(out, chosen);
    assert_eq!(told(&nodes, As::Read), told(&alone, As::Read));
}

#[test]
fn a_group_takes_what_is_wired_to_it_and_may_be_used_twice() {
    let mut nodes = mossy();

    let group = nodes
        .groups(&BTreeSet::from([id("grown")]))
        .expect("a group");
    let sockets = nodes.each[&group].sockets();

    assert_eq!(group.as_str(), "grown");
    assert_eq!(sockets.len(), 1);
    assert_eq!(sockets[0].name, "tufts");

    let copied = nodes.copies(&BTreeSet::from([group.clone()]));
    let again = Copied::read(&copied.written()).expect("nodes");
    let anew = nodes
        .takes_in(&again, [24.0, 24.0], false)
        .expect("they are taken in");

    assert_eq!(anew.iter().map(Id::as_str).collect::<Vec<_>>(), ["grown-2"]);

    nodes
        .joins(&wire("tufts"), (&id("grown-2"), "tufts"))
        .expect("it joins");
    nodes
        .joins(&wire("grown-2.grown-out"), (&id("moss"), "metal"))
        .expect("it joins");

    let text = told(&nodes, As::Read);

    assert!(
        text.contains("float grown_grown = remapped(tufts,"),
        "{text}"
    );
    assert!(
        text.contains("float grown_2_grown = remapped(tufts,"),
        "{text}"
    );
}

#[test]
fn a_node_called_anew_is_followed_by_every_wire_and_one_removed_takes_its_wires_with_it() {
    let mut nodes = mossy();

    assert_eq!(
        nodes.why_not_called(&id("tufts"), "moss"),
        Some(NotDone::IsTaken)
    );
    assert_eq!(
        nodes.why_not_called(&id("tufts"), "My tufts"),
        Some(NotDone::IsNoName)
    );

    nodes
        .calls(&id("tufts"), "patches")
        .expect("it is called so");

    assert_eq!(nodes.faults(), []);
    assert_eq!(
        nodes.each[&id("bumps")].wire("height"),
        Some(&wire("patches"))
    );

    nodes.removes(&BTreeSet::from([id("patches"), id("end")]));

    assert_eq!(nodes.faults(), []);
    assert!(nodes.end().is_some());
    assert_eq!(nodes.each[&id("bumps")].wire("height"), None);
}

#[test]
fn names_that_mean_something_in_slang_are_told_apart_from_it_and_no_two_are_told_alike() {
    let names = [
        "float",
        "float3",
        "place",
        "my",
        "wet-stone",
        "wetstone",
        "a-1",
        "a1",
        "lerp",
    ];
    let mut called: Vec<String> = names
        .iter()
        .map(|name| super::told::called(&id(name)))
        .chain([
            super::told::called(&id("a/b")),
            super::told::called(&id("a/float")),
        ])
        .collect();

    assert_eq!(
        called,
        [
            "float_", "float3_", "place_", "my_", "wetStone", "wetstone", "a_1", "a1", "lerp_",
            "a_b", "a_float"
        ]
    );

    called.sort();
    called.dedup();

    assert_eq!(called.len(), names.len() + 2);
}

#[test]
fn nodes_that_say_no_place_are_laid_before_what_reads_them_and_beside_nothing() {
    let laid = mossy().laid();

    assert!(laid[&id("tufts")][0] < laid[&id("bumps")][0]);
    assert!(laid[&id("bumps")][0] < laid[&id("rock")][0]);
    assert!(laid[&id("rock")][0] < laid[&id("laid")][0]);
    assert_eq!(laid[&id("end")], [600.0, 0.0]);

    let places: BTreeSet<[i64; 2]> = laid
        .values()
        .map(|lies| lies.map(|part| part as i64))
        .collect();

    assert_eq!(places.len(), laid.len());
}

struct NoPictures;

impl Lent for NoPictures {
    fn read(&self, _picture: &Node, at: Vec2) -> Option<Seen> {
        Some([at.x, at.y, 0.25, 1.0])
    }

    fn shared(&self, name: &str) -> Option<Value> {
        (name == "rain").then_some(Value::Number(0.75))
    }
}

fn met() -> Met {
    Met {
        spot: Vec2::new(0.25, 0.75),
        own: Vec3::new(0.3, 0.1, -0.2),
        world: Vec3::new(1.3, 0.1, -0.2),
        normal: Vec3::Z,
        from_the_eye: Vec3::new(0.0, 0.0, -2.0),
        tangent: Vec3::X,
        bitangent: Vec3::Y,
        tint: [1.0; 4],
        seconds: 2.0,
        thing: 3,
        across: 0.001,
        steps: [
            (Vec3::X * 0.001, Vec2::X * 0.001),
            (Vec3::NEG_Y * 0.001, Vec2::Y * 0.001),
        ],
    }
}

fn seen(nodes: &Nodes, of: &str) -> Seen {
    seen_by_hand(nodes, (&[], &wire(of)), vec![met()], &NoPictures)
        .expect("a value")
        .0[0]
}

#[test]
fn what_a_node_gives_is_worked_out_by_hand() {
    let nodes = nodes_of(&format!(
        "{HEAD}
[nodes.sum]
is = \"reckon\"
way = \"subtract\"
a = \"time\"
b = 0.5
[nodes.time]
is = \"seconds\"
rate = 0.5
[nodes.over]
is = \"shaped\"
a = \"sum\"
[nodes.tiles]
is = \"tiled\"
across = 4.0
down = 2.0
turned = 90.0
[nodes.wood]
is = \"picture\"
where = \"tiles\"
[nodes.leans]
is = \"relief\"
height = \"wide.x\"
deep = 1.0
[nodes.wide]
is = \"apart\"
value = \"here\"
[nodes.here]
is = \"place\"
[nodes.facing]
is = \"facing\"
[nodes.own]
is = \"code\"
[nodes.end]
is = \"end\"
"
    ));
    let near = |one: Seen, other: [f32; 3]| {
        one.iter()
            .zip(other)
            .all(|(one, other)| (one - other).abs() < 1e-3)
    };

    assert!(near(seen(&nodes, "sum"), [0.5, 0.0, 0.0]));
    assert!(near(seen(&nodes, "over"), [0.5, 0.0, 0.0]));
    assert!(near(seen(&nodes, "wood"), [-3.0, 0.5, 0.25]));
    assert!(near(seen(&nodes, "facing.facing"), [1.0, 0.0, 0.0]));

    let slope = 0.5_f32.sqrt();

    assert!(
        near(seen(&nodes, "leans"), [-slope, 0.0, slope]),
        "{:?}",
        seen(&nodes, "leans")
    );
    assert!(seen_by_hand(&nodes, (&[], &wire("own")), vec![met()], &NoPictures).is_err());
}

#[test]
fn a_material_of_values_is_begun_again_as_nodes_with_what_it_says() {
    let file = read("colour = [0.4, 0.3, 0.2]\nroughness = 0.3\nrelief_picture = \"wood.png\"\nstands_out = 2.0\n")
        .expect("a material");
    let nodes = Nodes::begun_from(file.says());
    let surface = &nodes.each[&id("surface")];

    assert_eq!(nodes.faults(), []);
    assert_eq!(surface.number("roughness"), 0.3);
    assert_eq!(surface.wire("colour"), Some(&wire("colour.value")));
    assert_eq!(surface.wire("normal"), Some(&wire("relief.normal")));
    assert_eq!(nodes.files(), BTreeSet::from(["wood.png".to_owned()]));

    let relief = &nodes.each[&id("relief")];

    assert_eq!(relief.text(FILE), "wood.png");
    assert_eq!(relief.text(HOLDS), "relief");
    assert_eq!(relief.number("strength"), 2.0);
}

#[test]
fn a_material_that_is_cut_or_lets_light_through_goes_on_doing_so_as_nodes() {
    let begun = |says: &str| Nodes::begun_from(read(says).expect("a material").says());

    let leaf = begun("colour_picture = \"leaf.png\"\nalpha = \"cut\"\nlets_through = 0.4\n");
    let film = begun("alpha = \"blended\"\nopacity = 0.5\n");
    let solid = begun("colour_picture = \"leaf.png\"\nopacity = 0.5\n");

    let surfaces = [&leaf, &film, &solid].map(|nodes| &nodes.each[&id("surface")]);

    assert_eq!(surfaces[0].wire("opacity"), Some(&wire("colours.alpha")));
    assert_eq!(surfaces[0].number("lets_through"), 0.4);
    assert_eq!(surfaces[1].number("opacity"), 0.5);
    assert_eq!(surfaces[2].wire("opacity"), None);
    assert!(!surfaces[2].says.contains_key("opacity"));
}

#[test]
fn a_material_with_a_sheen_keeps_it_as_nodes() {
    let begun = |says: &str| Nodes::begun_from(read(says).expect("a material").says());

    let plain = begun("sheen = [0.5, 0.25, 0.125]\nsheen_roughness = 0.75\n");
    let pictured = begun("sheen = [1.0, 1.0, 1.0]\nsheen_picture = \"nap.png\"\n");
    let none = begun("sheen_roughness = 0.75\nsheen_picture = \"nap.png\"\n");

    let [plain, pictured, none] =
        [&plain, &pictured, &none].map(|nodes| &nodes.each[&id("surface")]);

    assert_eq!(plain.says["sheen"], [0.5, 0.25, 0.125].into());
    assert_eq!(plain.number("sheen_roughness"), 0.75);
    assert_eq!(pictured.wire("sheen"), Some(&wire("sheen.colour")));
    assert_eq!(pictured.wire("sheen_roughness"), Some(&wire("sheen.alpha")));
    assert!(!none.says.contains_key("sheen") && !none.says.contains_key("sheen_roughness"));
}

#[test]
fn a_material_light_seeps_in_keeps_it_as_nodes() {
    let begun = |says: &str| Nodes::begun_from(read(says).expect("a material").says());

    let plain = begun("seeps = 0.5\nseeps_millimetres = [4.0, 2.0, 1.0]\nseeps_forward = 0.75\n");
    let pictured = begun(
        "seeps = 1.0\nseeps_millimetres = [4.0, 2.0, 1.0]\nseeps_picture = \"far.png\"\nseeps_forward_picture = \"ahead.png\"\n",
    );
    let none = begun("seeps_forward = 0.75\nseeps_picture = \"far.png\"\n");

    let [spoken, wired, silent] =
        [&plain, &pictured, &none].map(|nodes| &nodes.each[&id("surface")]);
    let times = &pictured.each[&id("millimetres")];

    assert_eq!(spoken.number("seeps"), 0.5);
    assert_eq!(spoken.says["seeps_millimetres"], [4.0, 2.0, 1.0].into());
    assert_eq!(spoken.number("seeps_forward"), 0.75);
    assert_eq!(wired.wire("seeps"), Some(&wire("seeping.alpha")));
    assert_eq!(
        wired.wire("seeps_millimetres"),
        Some(&wire("millimetres.value"))
    );
    assert_eq!(wired.wire("seeps_forward"), Some(&wire("ahead.value")));
    assert_eq!(times.wire("a"), Some(&wire("seeping.colour")));
    assert_eq!(times.says["b"], [4.0, 2.0, 1.0].into());
    assert!(silent.says.keys().all(|said| !said.starts_with("seeps")));
}

#[test]
fn a_material_with_a_coat_and_a_grain_keeps_them_as_nodes() {
    let begun = |says: &str| Nodes::begun_from(read(says).expect("a material").says());

    let plain = begun("coat = 0.75\ngrain = 0.5\ngrain_turned = 30.0\n");
    let pictured = begun(
        "coat = 0.5\ncoat_roughness = 0.25\ncoat_picture = \"coat.png\"\ncoat_relief_picture = \"orange.png\"\ncoat_stands_out = 0.5\ngrain = 0.75\ngrain_turned = 30.0\ngrain_picture = \"hair.png\"\n",
    );
    let none = begun("coat_picture = \"coat.png\"\ngrain_picture = \"hair.png\"\n");

    let [spoken, wired, silent] =
        [&plain, &pictured, &none].map(|nodes| &nodes.each[&id("surface")]);
    let by = |node: &str| &pictured.each[&id(node)];

    assert_eq!(spoken.number("coat"), 0.75);
    assert_eq!(spoken.number("coat_roughness"), 0.05);
    assert_eq!(spoken.number("grain"), 0.5);
    assert_eq!(spoken.number("grain_turned"), 30.0);

    for (socket, (channel, times)) in [
        ("coat", ("red", 0.5)),
        ("coat_roughness", ("green", 0.25)),
        ("grain", ("blue", 0.75)),
    ] {
        let reckons = by(wired.wire(socket).expect("a wire").from.as_str());
        let picture = reckons.wire("a").expect("a wire");

        assert_eq!(picture.gives.as_deref(), Some(channel));
        assert_eq!(by(picture.from.as_str()).text("holds"), "channels");
        assert_eq!(reckons.number("b"), times);
    }

    assert_eq!(wired.wire("coat_normal"), Some(&wire("coat-relief.normal")));
    assert_eq!(by("coat-relief").number("strength"), 0.5);
    assert_eq!(wired.wire("grain_turned"), Some(&wire("runs.value")));
    assert_eq!(by("runs").number("more"), 30.0);
    assert!(pictured.told(As::Read).is_ok());
    assert!(
        silent
            .says
            .keys()
            .all(|said| !said.starts_with("coat") && !said.starts_with("grain"))
    );
}

#[test]
fn every_sort_begins_whole_and_reads_back_as_it_is_written() {
    for about in Sort::all() {
        let mut node = Node::new(about.sort);

        for setting in about.settings {
            node.says
                .insert(setting.name.to_owned(), setting.holds.usual());
        }

        let mut nodes = Nodes::default();

        nodes.adds(node, about.name).expect("a node");

        let again = Nodes::read(nodes.table()).expect("they read back");

        assert_eq!(again, nodes, "{}", about.name);

        for choice in about
            .settings
            .iter()
            .filter_map(|setting| match setting.holds {
                Holds::OneOf(choices) => Some((setting.name, choices)),
                _ => None,
            })
        {
            assert!(!choice.1.is_empty(), "{}", choice.0);
        }
    }

    assert!(Node::new(Sort::Number).flag(OFFERED));
    assert_eq!(Node::new(Sort::Reckon).text(WAY), "add");
    assert_eq!(
        Node::new(Sort::Reckon).output(None).expect("one").name,
        VALUE
    );
}
