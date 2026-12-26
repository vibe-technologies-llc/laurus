use laurus_runtime::{Roots, SharedValues, material_among};
use laurus_scene::{
    EffectFile, MaterialFile,
    nodes::{About, Holds, Making, Node, ReadAsNodes, Report, Sort, Unwired},
};
use serde_json::{Value, json};

use super::{
    held::{Held, Open},
    refusal::{Refusal, Result},
};
use crate::{
    document::Stands,
    files::Kind,
    noding::{NotShown, read_as_nodes},
};

pub struct Lore {
    pub name: &'static str,
    pub is_of: &'static str,
    pub says: &'static str,
    making: Making,
    begins: fn() -> String,
    example: &'static str,
    how_it_is_written: &'static [&'static str],
}

const A_MATERIAL: &str = r#"
[nodes.patches]
is = "noise"
scale = 6.0

[nodes.tone]
is = "ramp"
value = "patches"
stops = [[0.35, 0.05, 0.12, 0.03], [0.65, 0.3, 0.26, 0.2]]

[nodes.wear]
is = "number"
usual = 0.7
hint = "How rough it is"

[nodes.look]
is = "surface"
colour = "tone"
roughness = "wear"

[nodes.end]
is = "end"
surface = "look"
"#;
const AN_EFFECT: &str = r#"
[nodes.shell]
is = "emitter"
births = "launch"
life = 1.5
varies = 0.0
motion = "climbs"
look = "glowing"

[nodes.launch]
is = "births"
a_second = 0.0
burst = 1
from = "point"

[nodes.climbs]
is = "moves"
speed = "how-fast"
spread = 5.0
weight = 1.0

[nodes.how-fast]
is = "number"
usual = 14.0
least = 5.0
most = 30.0
hint = "How fast it climbs, in metres a second"

[nodes.glowing]
is = "looks"
size = 0.15
colour = [1.0, 0.6, 0.3]
nits = 2000.0

[nodes.sparks]
is = "emitter"
births = "as-it-ends"
life = 1.2
motion = "every-way"
look = "burning"

[nodes.as-it-ends]
is = "let-go"
of = "shell"
when = "its end"
how_many = 80

[nodes.every-way]
is = "moves"
speed = 6.0
spread = 180.0
weight = 0.5

[nodes.burning]
is = "looks"
size = 0.08
colour = "cools"
nits = "fades"

[nodes.cools]
is = "life-colours"
stops = [[0, 1, 0.8, 0.4], [1, 1, 0.1, 0.02]]

[nodes.fades]
is = "life-curve"
stops = [[0, 4000], [0.7, 1500], [1, 0]]
"#;

const A_NODE: &str = "[nodes.<name>] is a node and is says its sort. What it takes and its settings are keys of it: a string where something is taken is a wire, naming the node it comes from, or <name>.<output> for any but the first it gives; a number or an array is a value of its own.";
const A_WIRE: &str = "A wire goes where it gives what is taken, or something narrower: a number into two, three or a colour, two into three, three and a colour into each other, a switch into a number.";
const WHERE_IT_LIES: &str =
    "lies = [x, y] is where a node lies on the canvas; left out, it is laid by what it reads.";

pub const OF_A_MATERIAL: Lore = Lore {
    name: "nodes",
    is_of: "a file of a material, which model.wears names",
    says: "A material made of nodes joined by wires: tables of the file, each node by its own name.",
    making: Making::Material,
    begins: || MaterialFile::default().written(),
    example: A_MATERIAL,
    how_it_is_written: &[
        A_NODE,
        A_WIRE,
        "The one node of the sort end is what is worn. Wires make no ring.",
        "number, colour, switch and picture nodes are properties of the material by their names unless offered is false: a material made after this one sets them in [values].",
        WHERE_IT_LIES,
        "code in the same file, naming a .slang, counts before the nodes, which are then only kept.",
        "show_as_nodes writes a material's .slang into it as nodes, keeping what no node says as lines of code.",
    ],
};
pub const OF_AN_EFFECT: Lore = Lore {
    name: "effect_nodes",
    is_of: "a file of an effect, which effect.file names",
    says: "An effect of particles made of nodes joined by wires: such a file holds nothing else, each node by its own name. show_effect says what is wrong with one and draws it.",
    making: Making::Effect,
    begins: || EffectFile::default().written(),
    example: AN_EFFECT,
    how_it_is_written: &[
        A_NODE,
        A_WIRE,
        "Each node of the sort emitter lets particles go, and an effect is all of them together: there is no node that ends it. An emitter takes a births node for how many and where, or a let-go node to be let go by the particles of another, and a moves, a looks and a strikes node. Wires make no ring.",
        "How one moves is settled as it is let go, so life, life-curve and life-colours go into looks alone; chance, born and handed go into both. What births, let-go and strikes take, and drag, varies, ragged and streaks, is the same for all.",
        "number, colour and switch nodes are what the effect offers by their names unless offered is false: an entity that plays it is given one by another hung from it, with value = { name, is, number }, or colour or set in place of number.",
        WHERE_IT_LIES,
    ],
};
pub const ALL: [&Lore; 2] = [&OF_A_MATERIAL, &OF_AN_EFFECT];

fn held(holds: Holds) -> String {
    let one_of = |choices: &[&str]| format!("one of {}", choices.join(", "));

    match holds {
        Holds::Number { usual, least, most } => {
            format!("a number from {least} to {most}, {usual} unsaid")
        }

        Holds::Whole { usual, least, most } => {
            format!("a whole number from {least} to {most}, {usual} unsaid")
        }

        Holds::Colour([red, green, blue]) => {
            format!("a linear colour, [{red}, {green}, {blue}] unsaid")
        }

        Holds::Flag(usual) => format!("true or false, {usual} unsaid"),
        Holds::OneOf(choices) => one_of(choices),
        Holds::Words => "words".to_owned(),
        Holds::File => "a picture of the project".to_owned(),
        Holds::Shared => "the name of a value the project shares".to_owned(),
        Holds::EffectFile => "a file of an effect of the project".to_owned(),
        Holds::Text(usual) => format!("lines of Slang, {usual:?} unsaid"),

        Holds::Stops { are_colours: true } => {
            "an array of [where, red, green, blue], where each no less than the last".to_owned()
        }

        Holds::Stops { are_colours: false } => {
            "an array of [where, how high], where each no less than the last".to_owned()
        }

        Holds::Named => {
            "an array of \"name: kind\", each then taken by the node as any other".to_owned()
        }
    }
}

fn unwired(unwired: Unwired, many: usize) -> Value {
    match unwired {
        Unwired::Own { usual, .. } if many == 1 => json!(usual[0]),
        Unwired::Own { usual, .. } => json!(usual[..many]),
        Unwired::Spot => json!("where the thing lays its pictures"),
        Unwired::OwnPlace => json!("the place on the thing, in metres"),
        Unwired::Normal => json!("as the thing faces"),
        Unwired::PlainSurface => json!("a plain surface"),
        Unwired::ItsOwnPicture => json!("the picture of its own"),
        Unwired::Plain(said) => json!(said),
    }
}

fn sort_described(about: &About) -> Value {
    let node = Node::new(about.sort);

    let settings: Vec<Value> = about
        .settings
        .iter()
        .map(|setting| {
            json!({
                "setting": setting.name,
                "holds": held(setting.holds),
                "says": setting.says,
            })
        })
        .collect();
    let takes: Vec<Value> = node
        .sockets()
        .iter()
        .map(|socket| {
            json!({
                "takes": socket.name,
                "of": socket.takes.name(),
                "unsaid_it_is": unwired(socket.unwired, socket.takes.numbers().unwrap_or(1)),
                "says": socket.says,
            })
        })
        .collect();
    let gives: Vec<Value> = node
        .outputs()
        .iter()
        .map(|output| {
            json!({ "gives": output.name, "of": output.gives.name(), "says": output.says })
        })
        .collect();

    json!({
        "is": about.name,
        "says": about.says,
        "settings": settings,
        "takes": takes,
        "gives": gives,
    })
}

impl Lore {
    pub fn named(name: &str) -> Option<&'static Self> {
        ALL.into_iter().find(|lore| lore.name == name)
    }

    pub fn an_example(&self) -> String {
        format!("{}{}", (self.begins)(), self.example)
    }

    pub fn told_in_a_line(&self) -> Value {
        json!({ "part": self.name, "is_of": self.is_of, "says": self.says })
    }

    pub fn described(&self) -> Value {
        let sorts: Vec<Value> = Sort::all_of(self.making).map(sort_described).collect();

        json!({
            "part": self.name,
            "is_of": self.is_of,
            "says": self.says,
            "how_it_is_written": self.how_it_is_written,
            "an_example": self.an_example(),
            "sorts": sorts,
        })
    }
}

const SHOWS_AS_NODES: &str = "show a material as nodes";

fn told_of(report: &Report) -> Value {
    let kept: Vec<Value> = report
        .kept
        .iter()
        .map(|kept| {
            json!({
                "text": kept.file,
                "from_line": kept.lines.first,
                "to_line": kept.lines.last,
                "why": kept.why.to_string(),
            })
        })
        .collect();

    json!({
        "statements_that_became_nodes": report.told_as_nodes,
        "kept_as_code": kept,
        "is_one_node_of_code": report.is_one_piece,
        "says": report.said(),
    })
}

impl Held {
    pub fn shows_as_nodes(&mut self, open: &mut Open, file: &str) -> Result<Value> {
        let (name, path) = self.ground().file(file, Kind::Material)?;

        open.document.takes_in_a_material(&Stands {
            file: name.clone(),
            path,
        })?;

        let roots = Roots::of(
            open.document.path(),
            Some(&self.project),
            &self.folders.sources,
        );
        let drafts = open.document.material_drafts();

        let resolved =
            material_among(&name, &drafts, |file| roots.found(file)).map_err(|source| {
                crate::error::Error::Runtime {
                    source: Box::new(source),
                }
            })?;
        let code = resolved.material.code.clone();

        if code.is_empty() || resolved.by_nodes.is_some() {
            return Err(Refusal::NotWrittenInSlang { file: name });
        }

        let shared = SharedValues::of(&roots);
        let not_shown = |source: NotShown| Refusal::NotShownAsNodes {
            file: name.clone(),
            source: Box::new(source),
        };

        let read = read_as_nodes(
            &code,
            &resolved.values,
            (&roots, &shared),
            &self.folders.library,
        )
        .map_err(not_shown)?;
        let Some(mut material) = open.document.material(&name).cloned() else {
            return Err(Refusal::NotWrittenInSlang { file: name });
        };

        let goes_back = read.is_what_its_nodes_tell(&material);

        if goes_back {
            crate::noding::goes_by_its_nodes(&mut material);
        } else {
            read.writes_into(&mut material);
        }

        open.document
            .has_a_material_say(SHOWS_AS_NODES, None, &name, &material)?;

        let ReadAsNodes { report, .. } = read.read;
        let mut told = if goes_back {
            json!({ "says": "The text is what its nodes tell, so it goes by them again" })
        } else {
            told_of(&report)
        };

        told["file"] = json!(name);
        told["slang_left_at"] = json!(code);

        Ok(told)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noding::flows_or_faults;

    #[test]
    fn the_example_told_is_a_material_with_nothing_wrong() {
        let example = MaterialFile::read(&OF_A_MATERIAL.an_example()).expect("a material");
        let nodes = example.nodes().expect("nodes");

        assert_eq!(nodes.faults(), []);
        assert!(nodes.told(laurus_scene::nodes::As::Worn).is_ok());
    }

    #[test]
    fn the_example_of_an_effect_is_one_with_nothing_wrong() {
        let example = EffectFile::read(&OF_AN_EFFECT.an_example()).expect("an effect");
        let flows = flows_or_faults("example.toml", example.nodes(), &Default::default());
        let offered = example.nodes().offers_an_effect();

        assert_eq!(flows.map(|flows| flows.len()), Ok(2));
        assert_eq!(offered.len(), 1);
    }

    #[test]
    fn every_sort_is_told_with_what_it_takes_and_gives() {
        for (lore, sort, takes, unsaid) in [
            (&OF_A_MATERIAL, "noise", 1, json!(4.0)),
            (&OF_AN_EFFECT, "births", 0, json!(30.0)),
        ] {
            let told = lore.described();
            let sorts = told["sorts"].as_array().expect("sorts");

            assert_eq!(sorts.len(), Sort::all_of(lore.making).count());
            assert!(sorts.iter().any(|told| {
                told["is"] == sort && told["takes"][takes]["unsaid_it_is"] == unsaid
            }));
        }
    }
}
