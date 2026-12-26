use crate::verb::{Gives, Refusal, Refuses, Takes, Verb};

const ID: (&str, Takes) = ("id", Takes::Text);
const IDS: (&str, Takes) = ("ids", Takes::Ids);
const IDS_GIVEN: Gives = Gives::List(&Gives::Text);
const A_PART: (&str, Takes) = ("part", Takes::Text);
const ALSO_IN_A_GAME: &[&str] = &["table_of"];

pub(super) fn is_only_for_a_tool(name: &str) -> bool {
    !ALSO_IN_A_GAME.contains(&name)
}

const fn asked_in_a_tool(
    (name, takes, gives): (&'static str, &'static [(&'static str, Takes)], Gives),
    (says, example): (&'static str, &'static str),
) -> Verb {
    Verb {
        name,
        takes,
        gives,
        refuses: &[],
        says,
        example,
        does: |_, _| Err(Refusal::ForAToolAlone),
    }
}

pub const VERBS_OF_TOOLS: &[Verb] = &[
    asked_in_a_tool(
        ("chosen", &[], IDS_GIVEN),
        (
            "The ids of the entities chosen as the tool was run, in the order of their ids, or those it has picked since.",
            "for id in chosen() {\n    print(id);\n}",
        ),
    ),
    asked_in_a_tool(
        ("pick", &[IDS], Gives::Nothing),
        (
            "Leaves these entities chosen, in place of those that were.",
            "pick(every_entity_with(\"lamp\"));",
        ),
    ),
    asked_in_a_tool(
        ("every_entity", &[], IDS_GIVEN),
        (
            "The ids of all entities of the scene as it is written, those a prefab brings included.",
            "print(every_entity().len());",
        ),
    ),
    asked_in_a_tool(
        ("every_entity_with", &[A_PART], IDS_GIVEN),
        (
            "The ids of the entities that have a part.",
            "for id in every_entity_with(\"lamp\") {\n    set_parts(id, #{ lamp: #{ lumens: 400 } });\n}",
        ),
    ),
    asked_in_a_tool(
        ("is_there", &[ID], Gives::Flag),
        (
            "Whether the scene has an entity of that id.",
            "if !is_there(\"post\") {\n    add(#{ id: \"post\" });\n}",
        ),
    ),
    asked_in_a_tool(
        ("name_of", &[ID], Gives::OrNothing(&Gives::Text)),
        (
            "The name an entity is shown by, or () where it has none.",
            "print(name_of(\"post\"));",
        ),
    ),
    asked_in_a_tool(
        ("parent_of", &[ID], Gives::OrNothing(&Gives::Text)),
        (
            "The id of what an entity hangs from, or () where it hangs from nothing.",
            "print(parent_of(\"post\"));",
        ),
    ),
    asked_in_a_tool(
        ("children_of", &[ID], IDS_GIVEN),
        (
            "The ids of what hangs from an entity, in the order they are shown.",
            "delete(children_of(\"post\"));",
        ),
    ),
    asked_in_a_tool(
        ("read_part", &[ID, A_PART], Gives::Anything),
        (
            "A part of an entity as a table of all its fields, those the scene leaves unsaid as they are then, or () where it has no such part.",
            "let place = read_part(\"post\", \"place\");\n\nprint(place.at.x);",
        ),
    ),
    asked_in_a_tool(
        ("read_whole", &[A_PART], Gives::Anything),
        (
            "A part of the scene as a whole, such as its sky, as a table of all its fields, or () where it has none.",
            "if read_whole(\"fog\") == () {\n    set_whole(#{ fog: #{} });\n}",
        ),
    ),
    asked_in_a_tool(
        ("standing", &[ID], Gives::Anything),
        (
            "Where an entity stands in the scene, whatever it hangs from, as a table of the fields of place.",
            "print(standing(\"post\").at);",
        ),
    ),
    asked_in_a_tool(
        ("free_id", &[("like", Takes::Text)], Gives::Text),
        (
            "An id no entity has yet: the one given, or it with a number behind it.",
            "add(#{ id: free_id(\"post\") });",
        ),
    ),
    asked_in_a_tool(
        ("set_parts", &[IDS, ("parts", Takes::Table)], Gives::Nothing),
        (
            "Gives fields of parts new values on one entity or several. Fields not named stay as they are, () is nothing, and a part that is not there is put there.",
            "set_parts(\"post\", #{ place: #{ at: vec(1, 0, 0), bearing: 90 } });",
        ),
    ),
    asked_in_a_tool(
        ("set_whole", &[("parts", Takes::Table)], Gives::Nothing),
        (
            "Gives fields of parts of the scene as a whole new values.",
            "set_whole(#{ sky: #{ sun_height: 20 } });",
        ),
    ),
    asked_in_a_tool(
        ("take_part", &[IDS, A_PART], Gives::Nothing),
        (
            "Takes a part away from one entity or several, each of which has to have it.",
            "take_part(every_entity_with(\"lamp\"), \"lamp\");",
        ),
    ),
    asked_in_a_tool(
        ("take_from_whole", &[A_PART], Gives::Nothing),
        (
            "Takes a part away from the scene as a whole.",
            "if read_whole(\"fog\") != () {\n    take_from_whole(\"fog\");\n}",
        ),
    ),
    asked_in_a_tool(
        ("add", &[("what", Takes::Table)], Gives::Text),
        (
            "Adds an entity and gives its id. What is a table of its id, which has to be free, and, where they are wanted, its name, the entity it hangs under, one it stands before or after, and its parts.",
            "add(#{ id: free_id(\"lamp\"), name: \"Lamp\", under: \"post\", parts: #{ lamp: #{} } });",
        ),
    ),
    asked_in_a_tool(
        ("place_prefab", &[("what", Takes::Table)], Gives::Text),
        (
            "Places a scene of the project as a prefab and gives the id of the entity that places it. What is a table of its file and, where they are wanted, all that add takes.",
            "place_prefab(#{ file: \"tree.toml\", parts: #{ place: #{ at: vec(4, 0, 0) } } });",
        ),
    ),
    asked_in_a_tool(
        ("duplicate", &[IDS], IDS_GIVEN),
        (
            "Copies entities with all that hangs from them and gives the ids of the copies.",
            "for id in duplicate(\"post\") {\n    set_parts(id, #{ place: #{ at: vec(2, 0, 0) } });\n}",
        ),
    ),
    asked_in_a_tool(
        ("hang", &[IDS, ("where", Takes::Table)], Gives::Nothing),
        (
            "Hangs entities elsewhere, where they stand in the scene. Where is a table of the entity they hang under, or of one they stand before or after; an empty one hangs them from nothing.",
            "hang(\"lamp\", #{ under: \"post\" });",
        ),
    ),
    asked_in_a_tool(
        ("set_down", &[IDS], IDS_GIVEN),
        (
            "Lets entities down onto what is solid beneath them in the scene as written, with all that hangs from them, and gives the ids of those that then lie on something. One with nothing solid beneath it stays where it is. A scene seen from the side is told by its outlines, and one seen from above is refused.",
            "let lies = set_down(chosen());\nif lies.is_empty() {\n    warns(\"nothing solid lies beneath what is chosen\");\n}",
        ),
    ),
    asked_in_a_tool(
        ("delete", &[IDS], Gives::Nothing),
        (
            "Takes entities out of the scene with all that hangs from them.",
            "delete(\"lamp\");",
        ),
    ),
    asked_in_a_tool(
        ("rename", &[ID, ("to", Takes::Table)], Gives::Text),
        (
            "Gives an entity another id, which all that names it follows, another name, or both, and gives the id it has then.",
            "rename(\"post\", #{ id: \"pole\", name: \"Pole\" });",
        ),
    ),
    asked_in_a_tool(
        ("take_back", &[IDS], Gives::Nothing),
        (
            "Leaves entities of a prefab as the prefab says. One that does not differ is refused.",
            "take_back(\"grove/tree\");",
        ),
    ),
    asked_in_a_tool(
        ("write_in", &[IDS], Gives::Nothing),
        (
            "Puts what differs of entities of a prefab into the prefab itself, so that every scene that places it has it. It is written to its file as the scene is saved.",
            "write_in(\"grove/tree\");",
        ),
    ),
    asked_in_a_tool(
        ("part_from_prefab", &[IDS], Gives::Nothing),
        (
            "Makes what a prefab brought entities of the scene itself.",
            "part_from_prefab(\"grove\");",
        ),
    ),
    asked_in_a_tool(
        ("seed", &[("number", Takes::Number)], Gives::Nothing),
        (
            "Begins the draws of random() anew from a number: the same number, the same draws. Without it every run of a tool draws alike.",
            "seed(7);\n\nprint(random(-180, 180));",
        ),
    ),
    Verb {
        refuses: &[Refuses::NoTable],
        ..asked_in_a_tool(
            ("table_of", &[("file", Takes::Text)], Gives::Anything),
            (
                "A TOML file of the project as a table of numbers, texts, flags, lists and tables, read from disk.",
                "let prices = table_of(\"prices.toml\");\n\nfor name in prices.keys() {\n    print(name);\n}",
            ),
        )
    },
    asked_in_a_tool(
        ("warns", &[("text", Takes::Text)], Gives::Nothing),
        (
            "Keeps a line as a warning and goes on with the run. Shown in the Tools pane, the messages and an agent's answer, even when nothing changed or the run fails later.",
            "warns(\"post has no place\");",
        ),
    ),
];
