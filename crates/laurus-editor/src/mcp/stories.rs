use serde_json::{Value, json};

pub struct Format {
    pub name: &'static str,
    is_of: &'static str,
    says: &'static str,
    example: &'static str,
    how_it_is_written: &'static [&'static str],
}

const A_STORY: &str = r#"laurus = "story"
version = 1
cast = "stories/people.toml"
begins = "greets"

[nodes.greets]
is = "talk"
x = 0.0
y = 0.0
lines = [
    { who = "watchman", says = "Halt.", seconds = 1.5, goes_on = true },
    { who = "watchman", says = "The gate is shut at dark.", mood = "stern" },
]
to = "asks"

[nodes.asks]
is = "question"
x = 280.0
y = 0.0
who = "watchman"
says = "What is it you want?"
answers = [
    { id = "pays", says = "Here is a coin.", when = "coins >= 1", to = "takes" },
    { id = "leaves", says = "Nothing. Good night." },
]

[nodes.takes]
is = "set"
x = 560.0
y = 0.0
name = "coins"
by = -1.0
to = "tells"

[nodes.tells]
is = "told"
x = 840.0
y = 0.0
word = "gate opens"
"#;
const A_CAST: &str = r#"laurus = "cast"
version = 1

[people.watchman]
name = "The watchman"

[people.mira]
key = "people.mira"
group = "voices"
"#;

pub const OF_A_STORY: Format = Format {
    name: "story_nodes",
    is_of: "a file of a story, which story.file names",
    says: "A talk that branches: nodes of lines, questions, turns and cutscenes, each saying which node comes after it.",
    example: A_STORY,
    how_it_is_written: &[
        "[nodes.<name>] is a node and is says its sort. Names are small letters, digits and single dashes. to names the node that comes next; without it the story ends there. begins names the first.",
        "talk has lines, each with who, a person of the cast; says, the words, or key, a key of the tables of words; and at will voice, a sound; mood, one of that person's; seconds, else as long as it takes to read; goes_on = true to go on by itself and not when pressed.",
        "question is asked as a line is, by who, says or key, voice and mood of the node, and has answers, each with an id of its own, says or key, when it can be given and to. An answer that says locked = {} is shown when it cannot be given, and locked = { says = \"…\" } or key says why; once = true is given once in a game. to of the node is where it goes when no answer can be given.",
        "chance goes one of its ways = [{ id, weight, when, to }], by weight, 1 unless said, among those whose when holds, never the same twice running while another is open; with none open it goes to to.",
        "if goes to where when holds and to otherwise where it does not. A condition is clauses joined by and: name, not name, or name with <, <=, >, >=, == or != and a number, all parted by spaces.",
        "set gives the variable name a value, true, a number or words, or adds a number to it with by. Conditions and scripts read it, and saves keep it. One no story has set is read from the script of the entity that plays the story, or of the nearest above.",
        "told calls told(word) of the scripts of the entity that plays it and all above. staged plays cutscene, an entity of the scene, and goes on at its end. jump goes on in file, another story.",
        "x and y are where a node lies on the canvas; 280 across and 160 down leave room.",
    ],
};
pub const OF_A_CAST: Format = Format {
    name: "cast",
    is_of: "a file of the people of stories, which cast in a story names",
    says: "Who speaks in stories, by the names their lines say in who. Many stories may share one.",
    example: A_CAST,
    how_it_is_written: &[
        "[people.<who>] is a person: name, or key of the tables of words, is what is shown; group is the group of sound their voice goes by.",
        "portrait is a picture shown beside what they say, and moods = { glad = \"glad.png\" } are others, for the lines that say that mood.",
    ],
};
pub const ALL: [&Format; 2] = [&OF_A_STORY, &OF_A_CAST];

impl Format {
    pub fn named(name: &str) -> Option<&'static Self> {
        ALL.into_iter().find(|format| format.name == name)
    }

    pub fn told_in_a_line(&self) -> Value {
        json!({ "part": self.name, "is_of": self.is_of, "says": self.says })
    }

    pub fn described(&self) -> Value {
        json!({
            "part": self.name,
            "is_of": self.is_of,
            "says": self.says,
            "how_it_is_written": self.how_it_is_written,
            "an_example": self.example,
        })
    }
}

#[cfg(test)]
mod tests {
    use laurus_runtime::Condition;
    use laurus_scene::{CastFile, StoryFile, story::Does};

    use super::*;

    #[test]
    fn the_examples_told_are_a_story_and_a_cast_with_nothing_wrong() {
        let story = StoryFile::read(OF_A_STORY.example).expect("a story");
        let cast = CastFile::read(OF_A_CAST.example).expect("a cast");

        assert_eq!(story.faults(), []);
        assert!(
            story
                .nodes
                .values()
                .flat_map(|node| node.does.conditions())
                .all(|when| Condition::read(when).is_ok())
        );
        assert_eq!(cast.people.len(), 2);
    }

    #[test]
    fn every_sort_of_node_is_told() {
        for does in Does::begun() {
            let sort = does.called();

            assert!(
                OF_A_STORY
                    .how_it_is_written
                    .iter()
                    .any(|said| said.starts_with(&format!("{sort} "))
                        || said.contains(&format!(". {sort} "))),
                "{sort}"
            );
        }
    }
}
