mod eval;

use glam::{Vec2, Vec3};

use self::eval::{Evaluator, shared_numbers, shelf_of};
use super::{NotUntold, ReadAsNodes, Why, Written};
use crate::{
    id::Id,
    material::{MaterialFile, Values},
    nodes::{
        As, Lent, MOST_NODES, Met, Node, Nodes, Seen, Sort, TEXT, USUAL,
        by_hand::worn_by_hand,
        tests::{GROUPED, MOSSY},
    },
    value::Value,
};

const EXAMPLES: &str = include_str!("../../../../laurus-editor/src/panels/nodes/examples.toml");
const GRAIN: &str = include_str!("../../../../../scenes/shaders/grain.slang");

const BY_HAND: [(&str, &str); 9] = [
    (
        "crust",
        include_str!("../../../../../scenes/shaders/crust.slang"),
    ),
    (
        "flagstones",
        include_str!("../../../../../scenes/shaders/flagstones.slang"),
    ),
    (
        "lacquered",
        include_str!("../../../../../scenes/shaders/lacquered.slang"),
    ),
    (
        "mossy",
        include_str!("../../../../../scenes/shaders/mossy.slang"),
    ),
    (
        "patina",
        include_str!("../../../../../scenes/shaders/patina.slang"),
    ),
    (
        "turned",
        include_str!("../../../../../scenes/shaders/turned.slang"),
    ),
    (
        "paint",
        include_str!("../../../../../scenes/puddles/materials/paint.slang"),
    ),
    (
        "plaster",
        include_str!("../../../../../scenes/puddles/materials/plaster.slang"),
    ),
    ("grain", GRAIN),
];

struct Nothing;

impl Lent for Nothing {
    fn read(&self, _picture: &Node, _at: Vec2) -> Option<Seen> {
        None
    }

    fn shared(&self, name: &str) -> Option<Value> {
        match shared_numbers(name)?.as_slice() {
            [number] => Some(Value::Number(f64::from(*number))),
            [x, y, z] => Some(Value::Three([*x, *y, *z].map(f64::from))),
            _ => None,
        }
    }
}

fn places() -> Vec<Met> {
    let mut seed = 0x2545_f491_u32;

    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 20_000) as f32 / 10_000.0 - 1.0
    };

    (0..400)
        .map(|nth| {
            let mut vector = || Vec3::new(next(), next(), next());

            let own = vector() * 3.0;
            let world = vector() * 5.0;
            let normal = vector().try_normalize().unwrap_or(Vec3::Y);
            let from_the_eye = vector() * 4.0;
            let tangent = normal.any_orthonormal_vector();

            Met {
                spot: Vec2::new(own.x * 1.3, own.y * 0.7),
                own,
                world,
                normal,
                from_the_eye,
                tangent,
                bitangent: normal.cross(tangent),
                tint: [0.2, 0.4, 0.6, 0.8],
                seconds: nth as f32 / 30.0,
                thing: nth * 37 + 5,
                across: (nth % 7) as f32 * 0.003,
                steps: [
                    (tangent * 0.01, Vec2::new(0.01, 0.0)),
                    (normal.cross(tangent) * 0.01, Vec2::new(0.0, 0.01)),
                ],
            }
        })
        .collect()
}

fn read_of(text: &str, values: &Values) -> ReadAsNodes {
    let mut texts = vec![Written {
        name: "surface.slang",
        says: text,
    }];

    if text.contains("import grain;") {
        texts.push(Written {
            name: "grain.slang",
            says: GRAIN,
        });
    }

    Nodes::untold(&texts, values).expect("nodes of the text")
}

fn codes(nodes: &Nodes) -> Vec<String> {
    nodes
        .each
        .values()
        .flat_map(|node| {
            let own = (node.is == Sort::Code).then(|| node.text(TEXT));

            own.into_iter().chain(codes(&node.within))
        })
        .collect()
}

fn worn(nodes: &Nodes) -> Vec<[f32; 12]> {
    let end = nodes
        .each
        .values()
        .find(|node| node.is == Sort::End)
        .expect("an end");

    match end.wire("surface") {
        Some(wire) => worn_by_hand(nodes, wire, places(), &Nothing).expect("worked out by hand"),
        None => places()
            .iter()
            .map(|met| {
                let [x, y, z] = met.normal.to_array();

                [0.5, 0.5, 0.5, 0.0, 0.6, 0.04, 1.0, x, y, z, 0.0, 1.0]
            })
            .collect(),
    }
}

fn assert_alike(one: &[[f32; 12]], other: &[[f32; 12]], of: &str) {
    assert_eq!(one.len(), other.len(), "{of}");

    for (at, (one, other)) in one.iter().zip(other).enumerate() {
        for (part, (a, b)) in one.iter().zip(other).enumerate() {
            let is_alike = (a - b).abs() <= 1e-4 * a.abs().max(1.0) || (a.is_nan() && b.is_nan());

            assert!(is_alike, "{of}: place {at} part {part} is {a} and {b}");
        }
    }
}

fn graph_of(group: &Node) -> Option<Nodes> {
    [
        ("end", "surface"),
        ("surface", "colour"),
        ("surface", "roughness"),
        ("surface", "metal"),
    ]
    .into_iter()
    .find_map(|(to, socket)| {
        let mut text =
            "laurus = \"material\"\nversion = 1\n[nodes.last]\nis = \"end\"\n".to_owned();

        if to == "surface" {
            text.push_str("surface = \"worn-it\"\n[nodes.worn-it]\nis = \"surface\"\n");
            text.push_str(&format!("{socket} = \"it\"\n"));
        } else {
            text.push_str("surface = \"it\"\n");
        }

        let mut nodes = MaterialFile::read(&text).ok()?.nodes()?.clone();

        nodes.each.extend(group.within.each.clone());

        if Id::new("end").is_some_and(|end| nodes.each.contains_key(&end)) {
            nodes.each.remove(&Id::new("last")?);
        }

        (nodes.faults().is_empty() && nodes.told(As::Read).is_ok()).then_some(nodes)
    })
}

fn graphs() -> Vec<(String, Nodes)> {
    let examples = Nodes::read(EXAMPLES.parse().expect("toml")).expect("nodes");
    let made = [("mossy", MOSSY), ("grouped", GROUPED)].map(|(name, text)| {
        let file = MaterialFile::read(text).expect("a material");

        (name.to_owned(), file.nodes().expect("nodes").clone())
    });

    examples
        .each
        .iter()
        .filter_map(|(name, group)| Some((name.to_string(), graph_of(group)?)))
        .chain(made)
        .collect()
}

#[test]
fn text_told_from_nodes_is_read_back_as_nodes_that_look_the_same() {
    let graphs = graphs();

    assert!(graphs.len() > 20, "{}", graphs.len());

    for (name, nodes) in graphs {
        let told = nodes.told(As::Read).expect("told");
        let read = read_of(&told.text, &told.values);
        let again = read.nodes.told(As::Read).expect("told again");

        if codes(&nodes).is_empty() {
            assert!(
                codes(&read.nodes).is_empty(),
                "{name}: {:?}\n{}",
                read.report.kept,
                told.text
            );

            assert_alike(&worn(&nodes), &worn(&read.nodes), &name);
        }

        assert!(!read.report.is_one_piece, "{name}");
        assert!(!again.text.is_empty(), "{name}");
    }
}

fn surface_of(body: &str) -> String {
    format!(
        "import laurus;\n\nstruct Properties\n{{\n    [Number(0.3, 0.0, 1.0)]\n    float share;\n}};\n\n\
         Surface surfaceAt(Place place, Properties my)\n{{\n    float2 at = place.spot.at;\n    \
         Surface surface = Surface(place);\n\n{body}\n\n    return surface;\n}}\n"
    )
}

const PITFALLS: [&str; 30] = [
    "surface.roughness = 1 / 2;",
    "surface.roughness = 7 / 2 * 0.1;",
    "surface.roughness = -7 / 2 * 0.1 + 0.5;",
    "surface.roughness = float(7) / 2 * 0.1;",
    "surface.roughness = 7.0 / 2 * 0.1;",
    "int count = 7;\n    count /= 2;\n    surface.roughness = count * 0.1;",
    "int count = 2.7;\n    surface.roughness = count * 0.1;",
    "surface.roughness = int(at.x * 5.0) * 0.1;",
    "surface.colour = my.share;",
    "surface.colour = 0.25;",
    "float3 wide = at.x;\n    surface.colour = wide * float3(1.0, 0.5, 0.25);",
    "float narrow = float3(at.x, at.y, 0.5);\n    surface.roughness = narrow;",
    "surface.colour = min(float3(at.x, at.y, 0.3), 0.5);",
    "surface.colour = max(float3(at.x, at.y, 0.3), float3(0.1, 0.2, 0.4));",
    "surface.colour = saturate(float3(at.x, at.y, 3.0));",
    "surface.colour = clamp(float3(at.x, at.y, 3.0), 0.1, 0.9);",
    "surface.colour = lerp(float3(0.1), float3(0.9), float3(at.x, at.y, my.share));",
    "surface.colour = lerp(float3(0.1, 0.2, 0.3), float3(0.9, 0.8, 0.7), my.share);",
    "surface.roughness = pow(at.x, 2.0);",
    "surface.roughness = pow(abs(at.x), 0.5);",
    "surface.roughness = sqrt(at.x);",
    "surface.roughness = at.x > 0.0 && at.y / at.x > 1.0 ? 0.2 : 0.8;",
    "surface.roughness = at.x > 0.0 || my.share > 0.5 ? 0.2 : 0.8;",
    "float held = at.x;\n    held += 0.5;\n    held *= held;\n    surface.roughness = held;",
    "float3 colour = float3(0.2);\n    colour.y = at.x;\n    surface.colour = colour;",
    "float level = 0.2;\n    if (at.x > 0.0)\n    {\n        level = 0.7;\n    }\n    surface.roughness = level;",
    "float level;\n    if (at.x > 0.0)\n        level = 0.7;\n    else\n        level = at.y;\n    surface.roughness = level;",
    "surface.roughness = smoothstep(0.2, 0.6, at.x);",
    "surface.roughness = frac(at.x * 3.0) + floor(at.y) * 0.125 - abs(at.x);",
    "surface.colour = place.own() * 0.1 + place.normal * 0.5;\n    surface.metal = at.x > at.y ? 1.0 : 0.0;",
];

#[test]
fn what_slang_and_the_nodes_work_out_differently_comes_to_the_same_values() {
    let mut in_nodes = 0;

    for body in PITFALLS {
        let text = surface_of(body);
        let read = read_of(&text, &Values::default());
        let shelf = shelf_of(&[("surface.slang", &text)]);
        let evaluator = Evaluator { shelf: &shelf };

        if !codes(&read.nodes).is_empty() {
            continue;
        }

        let by_hand: Vec<_> = places()
            .iter()
            .map(|met| evaluator.surface_at(met).expect("run by hand"))
            .collect();

        assert_alike(&by_hand, &worn(&read.nodes), body);
        in_nodes += 1;
    }

    assert!(in_nodes > 15, "{in_nodes}");
}

#[test]
fn a_surface_written_by_hand_that_is_wholly_nodes_looks_the_same() {
    let mut compared = Vec::new();

    for (name, text) in BY_HAND {
        let Ok(read) = Nodes::untold(&[Written { name, says: text }], &Values::default()) else {
            continue;
        };

        if !codes(&read.nodes).is_empty() {
            continue;
        }

        let shelf = shelf_of(&[(name, text)]);
        let evaluator = Evaluator { shelf: &shelf };
        let by_hand: Vec<_> = places()
            .iter()
            .map(|met| evaluator.surface_at(met).expect("run by hand"))
            .collect();

        assert_alike(&by_hand, &worn(&read.nodes), name);
        compared.push(name);
    }

    assert!(compared.contains(&"plaster"), "{compared:?}");
}

fn refused(text: &str) -> NotUntold {
    Nodes::untold(
        &[Written {
            name: "surface.slang",
            says: text,
        }],
        &Values::default(),
    )
    .expect_err("a text that is refused")
}

#[test]
fn what_no_node_says_is_kept_word_for_word_with_its_lines_and_why() {
    let body = "float sum = 0.0;\n    for (int i = 0; i < 4; i++)\n    {\n        \
                sum += noise(place.own() * float(i + 1));\n    }\n    surface.roughness = sum * 0.25;";
    let read = read_of(&surface_of(body), &Values::default());
    let code = codes(&read.nodes).join("\n");

    assert!(code.contains("for (int i = 0; i < 4; i++)"), "{code}");
    assert!(
        code.contains("sum += noise(place.own() * float(i + 1));"),
        "{code}"
    );
    assert!(
        read.report.kept.iter().any(|kept| kept.why == Why::Loops),
        "{:?}",
        read.report.kept
    );
    assert!(!read.report.is_one_piece);
    assert!(read.report.told_as_nodes > 0);
}

#[test]
fn a_text_nothing_can_be_told_apart_in_is_one_node_of_code_and_says_so() {
    let body = "if (at.x > 0.0)\n    {\n        return surface;\n    }\n    surface.metal = 1.0;";
    let read = read_of(&surface_of(body), &Values::default());
    let code = codes(&read.nodes).join("\n");

    assert!(code.contains("return surface;"), "{code}");
    assert!(code.contains("surface.metal = 1.0;"), "{code}");
    assert!(!read.report.kept.is_empty());
}

#[test]
fn a_property_is_offered_with_what_its_text_says_of_it() {
    let read = read_of(
        &surface_of("surface.roughness = my.share;"),
        &Values::default(),
    );
    let share = read
        .nodes
        .each
        .values()
        .find(|node| node.is == Sort::Number)
        .expect("the property");

    assert_eq!(share.number(USUAL), 0.3);
    assert_eq!(share.number("least"), 0.0);
    assert_eq!(share.number("most"), 1.0);
}

#[test]
fn a_comment_met_in_a_text_is_kept_in_the_report() {
    let read = read_of(
        &surface_of("surface.metal = 1.0; /* all metal */"),
        &Values::default(),
    );

    assert_eq!(read.report.comments.len(), 1);
}

#[test]
fn a_text_that_cannot_be_nodes_is_refused_with_why() {
    assert_eq!(
        refused("float one() { return 1.0; }"),
        NotUntold::HasNoSurface
    );
    assert!(matches!(
        refused("Surface surfaceAt(Place place, Properties my) {"),
        NotUntold::IsNotClosed { .. } | NotUntold::StopsAt { .. }
    ));
    assert!(matches!(
        refused("float a = `;"),
        NotUntold::HasAStrangeLetter { line: 1 }
    ));
}

#[test]
fn a_text_nested_or_sized_beyond_reason_is_refused_and_overflows_nothing() {
    let deep = format!(
        "surface.metal = {}1.0{};",
        "(".repeat(100_000),
        ")".repeat(100_000)
    );
    let long = surface_of(&"surface.metal += 0.001;\n".repeat(100_000));
    let many = surface_of(
        &(0..2_000)
            .map(|nth| format!("surface.metal += at.x * {nth}.5;\n"))
            .collect::<String>(),
    );

    refused(&surface_of(&deep));
    refused(&long);

    let read = Nodes::untold(
        &[Written {
            name: "surface.slang",
            says: &many,
        }],
        &Values::default(),
    );

    assert!(read.is_err() || read.is_ok_and(|read| read.nodes.count() <= MOST_NODES));
}
