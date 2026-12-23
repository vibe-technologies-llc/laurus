use laurus_scene::{
    MaterialFile,
    nodes::{About, Holds, Making, Node, Sort, Unwired},
};
use serde_json::{Value, json};

pub const NAME: &str = "nodes";
pub const IS_OF: &str = "a file of a material, which model.wears names";
pub const SAYS: &str =
    "A material made of nodes joined by wires: tables of the file, each node by its own name.";
const AN_EXAMPLE: &str = r#"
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
const HOW_IT_IS_WRITTEN: [&str; 6] = [
    "[nodes.<name>] is a node and is says its sort. What it takes and its settings are keys of it: a string where something is taken is a wire, naming the node it comes from, or <name>.<output> for any but the first it gives; a number or an array is a value of its own.",
    "A wire goes where it gives what is taken, or something narrower: a number into two, three or a colour, two into three, three and a colour into each other, a switch into a number.",
    "The one node of the sort end is what is worn. Wires make no ring.",
    "number, colour, switch and picture nodes are properties of the material by their names unless offered is false: a material made after this one sets them in [values].",
    "lies = [x, y] is where a node lies on the canvas; left out, it is laid by what it reads.",
    "code in the same file, naming a .slang, counts before the nodes, which are then only kept.",
];

pub fn an_example() -> String {
    format!("{}{AN_EXAMPLE}", MaterialFile::default().written())
}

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

pub fn described() -> Value {
    let sorts: Vec<Value> = Sort::all_of(Making::Material).map(sort_described).collect();

    json!({
        "part": NAME,
        "is_of": IS_OF,
        "says": SAYS,
        "how_it_is_written": HOW_IT_IS_WRITTEN,
        "an_example": an_example(),
        "sorts": sorts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_told_is_a_material_with_nothing_wrong() {
        let example = MaterialFile::read(&an_example()).expect("a material");
        let nodes = example.nodes().expect("nodes");

        assert_eq!(nodes.faults(), []);
        assert!(nodes.told(laurus_scene::nodes::As::Worn).is_ok());
    }

    #[test]
    fn every_sort_is_told_with_what_it_takes_and_gives() {
        let told = described();
        let sorts = told["sorts"].as_array().expect("sorts");

        assert_eq!(sorts.len(), Sort::all_of(Making::Material).count());
        assert!(sorts.iter().any(|sort| {
            sort["is"] == "noise" && sort["takes"][1]["unsaid_it_is"] == json!(4.0)
        }));
    }
}
