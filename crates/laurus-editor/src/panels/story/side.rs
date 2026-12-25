use egui::{Button, Id as Salt, Label, RichText, Sense, Ui, vec2};
use laurus_scene::{
    Id, Kind, Value,
    story::{
        Answer, Branch, Does, HEAVIEST_WAY, LONGEST_LINE, Line, MOST_ANSWERS, MOST_LINES,
        MOST_WAYS, Node, SHORTEST_LINE, Sets, Spoken, Way, Why, renaming,
    },
};

use super::{
    icon_of, kind_of, lines_of, name_of_a_person, opens, said_of_a_line, said_of_a_way,
    trying::begins_from,
    voiced,
    worded::{self, Asks, Worded},
    words_of, wrong_at,
};
use crate::{
    bench::{Bench, SpotOfAStory},
    glyph::Icon,
    look::{self, Marked},
    panels::{
        canvas::side::{
            aside, choose_among, condition_row, condition_row_called, name_row, name_row_called,
            row_called, scrolled, title, titled_with,
        },
        inspector::{
            material::name_of,
            noded::{OF_A_STORY, Row, VOICE, take_what_was_dropped},
        },
    },
    storying::Told,
    timing::cutscenes,
};

pub const DELETES: &str = "Delete the node";
pub const ADDS_A_LINE: &str = "Add a line";
pub const ADDS_AN_ANSWER: &str = "Add an answer";
pub const ADDS_A_WAY: &str = "Add a way";
pub const BEGINS_HERE: &str = "Begin the story here";
pub const MAKES_A_CAST: &str = "Make a cast";
const WORDS: &str = "Words";
const SAID: &str = "What is said";
const ANSWERED: &str = "What is answered";
const ENDS: &str = "Nothing, it ends here";
const NOBODY: &str = "Nobody";
const AS_USUAL: &str = "As usual";
const NOT_CHOSEN: &str = "None chosen";
const UNMET: [[&str; 2]; 2] = [
    ["hidden", "Not shown"],
    ["locked", "Shown, not to be chosen"],
];
const MOST_A_VARIABLE: f64 = 1e9;
const LETTERS_OF_A_NODE_SAID: usize = 40;
const BECOMES: [[&str; 2]; 5] = [
    ["true", "True"],
    ["false", "False"],
    ["number", "A number"],
    ["text", "Some text"],
    ["by", "More by"],
];

struct Beside<'a> {
    bench: &'a mut Bench,
    told: &'a Told,
    id: &'a Id,
    wide: f32,
    is_led: bool,
    drops: Vec<(SpotOfAStory, Vec<std::path::PathBuf>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turned {
    Up,
    Down,
    Away,
}

fn small(ui: &mut Ui, said: &str, colour: egui::Color32) {
    ui.add(Label::new(RichText::new(said).small().color(colour)).wrap());
}

pub fn show(ui: &mut Ui, bench: &mut Bench, told: &Told) {
    scrolled(ui, "story beside", |ui, wide| {
        match bench.storying.picked.chosen.len() {
            0 => of_the_whole(ui, bench, told, wide),

            1 => {
                let foremost = bench.storying.picked.foremost.clone();

                if let Some((id, node)) = foremost
                    .as_ref()
                    .and_then(|id| Some((id, told.story.nodes.get(id)?)))
                {
                    of_a_node(ui, bench, told, (id, node), wide);
                }
            }

            many => of_many(ui, bench, many),
        }
    });
}

fn of_many(ui: &mut Ui, bench: &mut Bench, many: usize) {
    title(ui, &format!("{many} nodes"));

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = look::SMALL;

        if ui.button("Duplicate").clicked() {
            bench.duplicates_the_chosen_of_the_story();
        }

        if ui.button("Delete").clicked() {
            bench.deletes_the_chosen_of_the_story();
        }
    });
}

fn nodes_offered(told: &Told, bench: &Bench) -> Vec<[String; 2]> {
    told.story
        .nodes
        .iter()
        .map(|(id, node)| {
            let said = said_of_a_node(told, bench, node);

            [id.to_string(), format!("{id}, {said}")]
        })
        .collect()
}

fn said_of_a_node(told: &Told, bench: &Bench, node: &Node) -> String {
    let said = node.does.spoken().first().map_or_else(
        || {
            let kind = kind_of(&node.does);

            lines_of(told, &bench.speaking, &node.does)
                .first()
                .map_or_else(|| kind.to_owned(), |line| format!("{kind}: {}", line.says))
        },
        |spoken| said_of_a_line(told, &bench.speaking, spoken),
    );

    if said.chars().count() > LETTERS_OF_A_NODE_SAID {
        said.chars()
            .take(LETTERS_OF_A_NODE_SAID)
            .chain(['…'])
            .collect()
    } else {
        said
    }
}

fn chosen_among(
    ui: &mut Ui,
    salt: &str,
    held: &str,
    choices: &[[String; 2]],
    of_nothing: &str,
) -> Option<String> {
    let mut becomes = held.to_owned();
    let choices: Vec<[&str; 2]> = [["", ""]]
        .into_iter()
        .chain(
            choices
                .iter()
                .map(|[of, said]| [of.as_str(), said.as_str()]),
        )
        .collect();

    choose_among(ui, salt, &mut becomes, &choices, of_nothing);
    (becomes != held).then_some(becomes)
}

fn of_the_whole(ui: &mut Ui, bench: &mut Bench, told: &Told, wide: f32) {
    title(ui, &name_of(&told.file));

    let begins = told.story.begins.as_ref().map_or("", Id::as_str);
    let nodes = nodes_offered(told, bench);

    let begun = row_called(ui, ("Begins at", "Where the story begins"), wide, |ui| {
        chosen_among(ui, "begins", begins, &nodes, "Nowhere yet")
    });

    if let Some(id) = begun.as_deref().and_then(Id::new) {
        bench.begins_the_story_with(&id);
    }

    let mut casts = bench.casts_there();
    let held = told.story.cast.as_str();

    if !held.is_empty() && !casts.iter().any(|cast| cast == held) {
        casts.push(held.to_owned());
    }

    let casts: Vec<[String; 2]> = casts
        .into_iter()
        .map(|cast| [cast.clone(), name_of(&cast)])
        .collect();

    let chosen = row_called(ui, ("Cast", "The people of the story"), wide, |ui| {
        chosen_among(ui, "cast", held, &casts, NOT_CHOSEN)
    });

    if let Some(cast) = chosen {
        bench.has_the_story_told_by(&cast);
    }

    if held.is_empty() {
        aside(ui, "People are kept in a file many stories can share");

        if ui.button(MAKES_A_CAST).clicked()
            && let Some(cast) = bench.makes_a_cast(None)
        {
            bench.has_the_story_told_by(&cast);
        }
    } else if !told.is_its_cast_there {
        small(ui, "That cast is not in the project", look::WARNING);
    }

    ui.add_space(look::SPACE);
    small(ui, "Choose a node, or press A to add one", look::DIM);
}

fn of_a_node(ui: &mut Ui, bench: &mut Bench, told: &Told, (id, node): (&Id, &Node), wide: f32) {
    let headed = (icon_of(&node.does), kind_of(&node.does));
    let deletes = titled_with(ui, headed, DELETES, |ui| begins_from(ui, bench, id));

    if let Some(wrong) = wrong_at(told, id) {
        small(ui, &wrong, look::WARNING);
    }

    let named = name_row(
        ui,
        Salt::unique("name of a node of a story").with(id),
        wide,
        id.as_str(),
        |typed| {
            renaming(id, typed, |anew| told.story.nodes.contains_key(anew))
                .err()
                .map(|why| why.to_string())
        },
    );

    let mut does = node.does.clone();
    let mut beside = Beside {
        bench,
        told,
        id,
        wide,
        is_led: false,
        drops: Vec::new(),
    };

    ui.push_id(id, |ui| beside.shows(ui, &mut does));

    let Beside { is_led, drops, .. } = beside;

    if does != node.does {
        let hand = is_led.then(|| bench.hand());

        bench.has_a_node_of_the_story_do(id, does, hand);
    }

    for (spot, files) in drops {
        bench.brings_into_a_story(files, &told.file, spot);
    }

    if told.story.begins.as_ref() != Some(id) && ui.button(BEGINS_HERE).clicked() {
        bench.begins_the_story_with(id);
    }

    if let Some(anew) = named {
        bench.calls_a_node_of_the_story(id, &anew);
    }

    if deletes {
        bench.deletes_the_chosen_of_the_story();
    }
}

fn turned<Item>(items: &mut Vec<Item>, at: usize, turned: Turned) -> usize {
    match turned {
        Turned::Up if at > 0 => {
            items.swap(at, at - 1);

            at - 1
        }

        Turned::Down if at + 1 < items.len() => {
            items.swap(at, at + 1);

            at + 1
        }

        Turned::Away => {
            items.remove(at);

            at.min(items.len().saturating_sub(1))
        }

        Turned::Up | Turned::Down => at,
    }
}

fn turns(ui: &mut Ui, (at, count): (usize, usize), what: &str) -> Option<Turned> {
    let turn = |ui: &mut Ui, icon, said: &str, turned, can| {
        ui.add_enabled_ui(can, |ui| {
            look::icon_button(ui, icon, said)
                .on_hover_text(said)
                .clicked()
        })
        .inner
        .then_some(turned)
    };

    let away = turn(
        ui,
        Icon::Delete,
        &format!("Delete {what}"),
        Turned::Away,
        true,
    );
    let down = turn(
        ui,
        Icon::Lower,
        &format!("Move {what} down"),
        Turned::Down,
        at + 1 < count,
    );
    let up = turn(
        ui,
        Icon::Raise,
        &format!("Move {what} up"),
        Turned::Up,
        at > 0,
    );

    away.or(down).or(up)
}

fn headed(
    ui: &mut Ui,
    said: &str,
    at_its_end: impl FnOnce(&mut Ui) -> Option<Turned>,
) -> Option<Turned> {
    ui.add_space(look::TIGHT);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let turned = at_its_end(ui);

            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(Label::new(look::title(said)).truncate());
            });

            turned
        })
        .inner
    })
    .inner
}

impl Beside<'_> {
    fn text(
        &self,
        ui: &mut Ui,
        name: &str,
        (label, said): (&str, &str),
        held: &str,
    ) -> Option<String> {
        worded::text(ui, self.bench, (name, self.wide), (label, said), held)
    }

    fn of_words(
        &mut self,
        ui: &mut Ui,
        (what, of_nothing, within): (&str, &str, &str),
        worded: Worded<'_>,
    ) {
        let asks = Asks {
            salt: Salt::unique("words of a story").with(within),
            what,
            words: WORDS,
            of_nothing,
            file: &self.told.file,
            within,
            wide: self.wide,
        };

        worded::show(ui, self.bench, &asks, worded);
    }

    fn number(
        &mut self,
        ui: &mut Ui,
        (label, said): (&str, &str),
        held: f64,
        ([least, most], unit): ([f64; 2], &'static str),
    ) -> Option<f64> {
        let shown = Row {
            part: OF_A_STORY,
            name: label,
            said,
            kind: Kind::number(least, most, unit),
            usual: None,
            is_whole: false,
        };

        let changed = row_called(ui, (label, said), self.wide, |ui| {
            shown.show(ui, &Value::Number(held), self.bench)
        });

        match changed {
            Some(Value::Number(number)) => {
                self.is_led = true;

                Some(number)
            }

            _ => None,
        }
    }

    fn shows(&mut self, ui: &mut Ui, does: &mut Does) {
        match does {
            Does::Talk { lines, .. } => self.of_a_talk(ui, lines),

            Does::Question { asks, .. } => {
                self.of_what_is_said(ui, asks, ("the question", 0));
                self.of_answers(ui, does);
            }

            Does::If { when, .. } => {
                let salt = Salt::unique("condition of a story").with(self.id);

                if let Some(typed) = condition_row(ui, salt, self.wide, when) {
                    *when = typed;
                }
            }

            Does::Set { name, sets, .. } => {
                if let Some(typed) =
                    self.text(ui, "variable", ("Variable", "Variable it sets"), name)
                {
                    typed.trim().clone_into(name);
                }

                self.of_what_it_becomes(ui, sets);
            }

            Does::Told { word, .. } => {
                if let Some(typed) = self.text(ui, "word", ("Word", "Word told"), word) {
                    typed.trim().clone_into(word);
                }
            }

            Does::Staged { cutscene, .. } => self.of_a_cutscene(ui, cutscene),
            Does::Chance { .. } => self.of_ways(ui, does),
            Does::Jump { file } => self.of_another_story(ui, file),
        }

        self.of_where_it_leads(ui, does);
    }

    fn of_a_talk(&mut self, ui: &mut Ui, lines: &mut Vec<Line>) {
        let count = lines.len();
        let stood = self.bench.storying.line.min(count.saturating_sub(1));

        title(ui, "Lines");

        for (at, line) in lines.iter().enumerate() {
            let said = said_of_a_line(self.told, &self.bench.speaking, &line.spoken);

            if a_line(ui, (at, &said), at == stood) {
                self.bench.storying.line = at;
            }
        }

        if ui
            .add_enabled(
                count < MOST_LINES,
                Button::new((Icon::Add.atom(), ADDS_A_LINE)),
            )
            .clicked()
        {
            let who = lines.get(stood).and_then(|line| line.spoken.who.clone());
            let added = if count == 0 { 0 } else { stood + 1 };

            lines.insert(
                added,
                Line {
                    spoken: Spoken {
                        who,
                        ..Spoken::default()
                    },
                    ..Line::default()
                },
            );
            self.bench.storying.line = added;

            return;
        }

        let Some(line) = lines.get_mut(stood) else {
            return;
        };
        let what = format!("line {}", stood + 1);

        let asked = headed(ui, &format!("Line {}", stood + 1), |ui| {
            turns(ui, (stood, count), &what)
        });

        ui.push_id(("line", stood), |ui| {
            self.of_what_is_said(ui, &mut line.spoken, (&what, stood));
            self.of_how_long(ui, line, &what);
        });

        if let Some(asked) = asked {
            self.bench.storying.line = turned(lines, stood, asked);
        }
    }

    fn of_what_is_said(&mut self, ui: &mut Ui, spoken: &mut Spoken, (what, line): (&str, usize)) {
        self.of_who_says_it(ui, spoken, what);

        let named = |field: &str| format!("{field} of {what}");

        self.of_words(
            ui,
            (what, SAID, &format!("{}.{}", self.id, line + 1)),
            Worded {
                key: &mut spoken.key,
                says: &mut spoken.says,
            },
        );

        if let Some(file) = self.text(ui, VOICE, ("Voice", &named("Voice")), &spoken.voice) {
            spoken.voice = file;
        }

        voiced::show(ui, self.bench, (what, &spoken.voice));

        if let Some((_, files)) = take_what_was_dropped(ui) {
            self.drops.push((
                SpotOfAStory::Voice {
                    node: self.id.clone(),
                    line,
                },
                files,
            ));
        }
    }

    fn of_who_says_it(&self, ui: &mut Ui, spoken: &mut Spoken, what: &str) {
        let people = &self.told.cast.people;
        let who = spoken.who.as_ref().map_or("", Id::as_str);
        let offered: Vec<[String; 2]> = people
            .keys()
            .map(|id| {
                [
                    id.to_string(),
                    name_of_a_person(self.told, &self.bench.speaking, id),
                ]
            })
            .collect();

        let chosen = row_called(
            ui,
            ("Speaker", &format!("Speaker of {what}")),
            self.wide,
            |ui| chosen_among(ui, "speaker", who, &offered, NOBODY),
        );

        if let Some(who) = chosen {
            spoken.who = Id::new(&who);
        }

        let moods: Vec<[String; 2]> = spoken
            .who
            .as_ref()
            .and_then(|who| people.get(who))
            .map(|person| {
                person
                    .moods
                    .keys()
                    .map(|mood| [mood.to_string(), look::spoken(mood.as_str())])
                    .collect()
            })
            .unwrap_or_default();

        if moods.is_empty() && spoken.mood.is_empty() {
            return;
        }

        let chosen = row_called(ui, ("Mood", &format!("Mood of {what}")), self.wide, |ui| {
            chosen_among(ui, "mood", &spoken.mood, &moods, AS_USUAL)
        });

        if let Some(mood) = chosen {
            spoken.mood = mood;
        }
    }

    fn of_how_long(&mut self, ui: &mut Ui, line: &mut Line, what: &str) {
        let reads = laurus_runtime::seconds_to_read(&words_of(
            &self.bench.speaking,
            &line.spoken.key,
            &line.spoken.says,
        ));
        let mut is_said = line.seconds.is_some();

        let changed = row_called(
            ui,
            ("Own time", &format!("Own time of {what}")),
            self.wide,
            |ui| {
                let ticked = look::switch(ui, &mut is_said, &format!("Own time of {what}"))
                    .on_hover_text("Without it a line lasts as long as it takes to read");

                if line.seconds.is_none() {
                    ui.label(RichText::new(format!("{reads:.1} s to read")).color(look::DIM));
                }

                ticked.changed()
            },
        );

        if changed {
            line.seconds = is_said.then_some((reads * 10.0).round() / 10.0);
        }

        if let Some(held) = line.seconds {
            let range = ([SHORTEST_LINE, LONGEST_LINE], "s");
            let said = format!("Seconds of {what}");

            if let Some(seconds) = self.number(ui, ("Lasts", &said), held, range) {
                line.seconds = Some(seconds);
            }
        }

        let said = format!("{} goes on by itself", what_begins(what));

        row_called(ui, ("Goes on", &said), self.wide, |ui| {
            look::switch(ui, &mut line.goes_on, &said)
                .on_hover_text("On once its time is over, with nothing pressed");
            ui.label(
                RichText::new(if line.goes_on {
                    "by itself"
                } else {
                    "when pressed"
                })
                .color(look::DIM),
            );
        });
    }

    fn of_answers(&mut self, ui: &mut Ui, does: &mut Does) {
        let nodes = nodes_offered(self.told, self.bench);
        let mut asked = None;
        let mut is_added = false;

        if let Does::Question { answers, .. } = does {
            let ids: Vec<Id> = answers.iter().map(|answer| answer.id.clone()).collect();
            let count = answers.len();

            for (at, answer) in answers.iter_mut().enumerate() {
                let what = format!("answer {}", at + 1);
                let turned = headed(ui, &format!("Answer {}", at + 1), |ui| {
                    turns(ui, (at, count), &what)
                });

                asked = asked.or(turned.map(|turned| (at, turned)));

                ui.push_id(("answer", answer.id.clone()), |ui| {
                    let named = |field: &str| format!("{field} of {what}");

                    self.of_words(
                        ui,
                        (&what, ANSWERED, &format!("{}.{}", self.id, answer.id)),
                        Worded {
                            key: &mut answer.key,
                            says: &mut answer.says,
                        },
                    );

                    let salt = Salt::unique("condition of an answer").with((self.id, &answer.id));

                    if let Some(typed) = condition_row_called(
                        ui,
                        (salt, &named("Condition")),
                        self.wide,
                        &answer.when,
                    ) {
                        answer.when = typed;
                    }

                    self.of_what_is_unmet(ui, answer, &what);
                    self.of_how_often(ui, answer, &what);
                    self.of_where_one_goes(ui, (&mut answer.to, &nodes), &what);

                    if let Some(anew) =
                        self.of_its_name(ui, ("name of an answer", &answer.id, &ids), &what)
                    {
                        answer.id = anew;
                    }
                });
            }

            is_added = ui
                .add_enabled(
                    count < MOST_ANSWERS,
                    Button::new((Icon::Add.atom(), ADDS_AN_ANSWER)),
                )
                .clicked();

            if let Some((at, asked)) = asked {
                turned(answers, at, asked);
            }
        }

        if is_added {
            does.adds_an_answer(&self.told.story.given_once()).ok();
        }
    }

    fn of_what_is_unmet(&mut self, ui: &mut Ui, answer: &mut Answer, what: &str) {
        let held = if answer.locked.is_some() {
            "locked"
        } else {
            "hidden"
        };
        let mut becomes = held.to_owned();

        row_called(
            ui,
            ("Unmet", &format!("What {what} is when it cannot be given")),
            self.wide,
            |ui| choose_among(ui, "unmet", &mut becomes, &UNMET, NOT_CHOSEN),
        );

        if becomes != held {
            answer.locked = (becomes == "locked").then(Why::default);
        }

        let within = format!("{}.{}.why", self.id, answer.id);

        if let Some(why) = &mut answer.locked {
            self.of_words(
                ui,
                (&format!("why of {what}"), "Why it cannot be given", &within),
                Worded {
                    key: &mut why.key,
                    says: &mut why.says,
                },
            );
        }
    }

    fn of_how_often(&mut self, ui: &mut Ui, answer: &mut Answer, what: &str) {
        let said = format!("{} is given once", what_begins(what));
        let mut is_once = answer.once;

        let changed = row_called(ui, ("Once", &said), self.wide, |ui| {
            look::switch(ui, &mut is_once, &said)
                .on_hover_text("Once given in a game it is not offered again")
                .changed()
        });

        if changed {
            answer.once = is_once;

            if is_once {
                answer.id = self.told.story.a_name_given_once(self.id, &answer.id);
            }
        }
    }

    fn of_where_one_goes(
        &mut self,
        ui: &mut Ui,
        (wire, nodes): (&mut Option<Id>, &[[String; 2]]),
        what: &str,
    ) {
        let to = wire.as_ref().map_or("", Id::as_str);
        let led = row_called(
            ui,
            ("Leads to", &format!("Where {what} leads")),
            self.wide,
            |ui| chosen_among(ui, "leads to", to, nodes, ENDS),
        );

        if let Some(to) = led {
            *wire = Id::new(&to);
        }
    }

    fn of_its_name(
        &self,
        ui: &mut Ui,
        (salt, held, ids): (&str, &Id, &[Id]),
        what: &str,
    ) -> Option<Id> {
        let salt = Salt::unique(salt).with((self.id, held));
        let why_not = |typed: &str| {
            renaming(held, typed, |anew| ids.contains(anew))
                .err()
                .map(|why| why.to_string())
        };

        name_row_called(
            ui,
            (salt, &format!("Name of {what}")),
            self.wide,
            held.as_str(),
            why_not,
        )
        .and_then(|typed| Id::new(&typed))
    }

    fn of_ways(&mut self, ui: &mut Ui, does: &mut Does) {
        let nodes = nodes_offered(self.told, self.bench);
        let mut asked = None;
        let mut is_added = false;

        if let Does::Chance { ways, .. } = does {
            let ids: Vec<Id> = ways.iter().map(|way| way.id.clone()).collect();
            let count = ways.len();

            for (at, way) in ways.iter_mut().enumerate() {
                let what = format!("way {}", at + 1);
                let turned = headed(ui, &format!("Way {}", at + 1), |ui| {
                    turns(ui, (at, count), &what)
                });

                asked = asked.or(turned.map(|turned| (at, turned)));

                ui.push_id(("way", way.id.clone()), |ui| {
                    self.of_a_way(ui, way, &what, (&nodes, &ids));
                });
            }

            is_added = ui
                .add_enabled(
                    count < MOST_WAYS,
                    Button::new((Icon::Add.atom(), ADDS_A_WAY)),
                )
                .clicked();

            if let Some((at, asked)) = asked {
                turned(ways, at, asked);
            }
        }

        if is_added {
            does.adds_a_way().ok();
        }
    }

    fn of_a_way(
        &mut self,
        ui: &mut Ui,
        way: &mut Branch,
        what: &str,
        (nodes, ids): (&[[String; 2]], &[Id]),
    ) {
        let said = format!("Weight of {what}");
        let range = ([0.0, HEAVIEST_WAY], "");

        if let Some(weight) = self.number(ui, ("Weight", &said), way.weighs(), range) {
            way.weight = Some(weight);
        }

        let salt = Salt::unique("condition of a way").with((self.id, &way.id));
        let named = format!("Condition of {what}");

        if let Some(typed) = condition_row_called(ui, (salt, &named), self.wide, &way.when) {
            way.when = typed;
        }

        self.of_where_one_goes(ui, (&mut way.to, nodes), what);

        if let Some(anew) = self.of_its_name(ui, ("name of a way", &way.id, ids), what) {
            way.id = anew;
        }
    }

    fn of_what_it_becomes(&mut self, ui: &mut Ui, sets: &mut Sets) {
        let held = match sets {
            Sets::To(Value::Flag(true)) => "true",
            Sets::To(Value::Flag(false)) => "false",
            Sets::To(Value::Text(_)) => "text",
            Sets::To(_) => "number",
            Sets::By(_) => "by",
        };
        let mut becomes = held.to_owned();

        row_called(ui, ("Becomes", "What it becomes"), self.wide, |ui| {
            choose_among(ui, "becomes", &mut becomes, &BECOMES, NOT_CHOSEN);
        });

        if becomes != held {
            *sets = match becomes.as_str() {
                "true" => Sets::To(Value::Flag(true)),
                "false" => Sets::To(Value::Flag(false)),
                "text" => Sets::To(Value::Text(String::new())),
                "by" => Sets::By(1.0),
                _ => Sets::To(Value::Number(0.0)),
            };

            return;
        }

        let range = ([-MOST_A_VARIABLE, MOST_A_VARIABLE], "");

        match sets {
            Sets::To(Value::Number(held)) => {
                if let Some(number) = self.number(ui, ("Number", "Number it becomes"), *held, range)
                {
                    *held = number;
                }
            }

            Sets::By(held) => {
                if let Some(number) = self.number(ui, ("By", "How much more"), *held, range) {
                    *held = number;
                }
            }

            Sets::To(Value::Text(held)) => {
                if let Some(text) = self.text(ui, "becomes", ("Text", "Text it becomes"), held) {
                    *held = text;
                }
            }

            Sets::To(_) => {}
        }
    }

    fn of_a_cutscene(&self, ui: &mut Ui, cutscene: &mut Option<Id>) {
        let there: Vec<[String; 2]> = self
            .bench
            .document
            .as_ref()
            .map(|document| {
                cutscenes(document)
                    .map(|(id, written)| {
                        let said = written
                            .name
                            .as_ref()
                            .map_or_else(|| id.to_string(), |name| format!("{name} ({id})"));

                        [id.to_string(), said]
                    })
                    .collect()
            })
            .unwrap_or_default();

        let held = cutscene.as_ref().map_or("", Id::as_str);
        let is_there = there.iter().any(|[id, _]| id == held);
        let chosen = row_called(ui, ("Cutscene", "Cutscene"), self.wide, |ui| {
            chosen_among(ui, "cutscene", held, &there, NOT_CHOSEN)
        });

        if !held.is_empty() && !is_there {
            small(
                ui,
                "No cutscene of this scene is called that",
                look::WARNING,
            );
        }

        if there.is_empty() {
            small(ui, "The scene has no cutscene yet", look::DIM);
        }

        if let Some(chosen) = chosen {
            *cutscene = Id::new(&chosen);
        }
    }

    fn of_another_story(&mut self, ui: &mut Ui, file: &mut String) {
        self.bench.looks_over_the_stories();

        let there: Vec<[String; 2]> = self
            .bench
            .storying
            .shelf
            .stories()
            .map(|(file, _)| [file.to_owned(), name_of(file)])
            .collect();
        let is_there = there.iter().any(|[of, _]| of == file);

        let chosen = row_called(ui, ("Story", "Story it goes on in"), self.wide, |ui| {
            chosen_among(ui, "another story", file, &there, NOT_CHOSEN)
        });

        if !file.is_empty() && !is_there {
            small(ui, "That story is not in the project", look::WARNING);
        }

        if let Some(chosen) = chosen {
            *file = chosen;
        }
    }

    fn of_where_it_leads(&mut self, ui: &mut Ui, does: &mut Does) {
        let nodes = nodes_offered(self.told, self.bench);
        let ways: Vec<Way> = does
            .ways()
            .into_iter()
            .map(|(way, _)| way)
            .filter(|way| !matches!(way, Way::Answered(_) | Way::Chanced(_)))
            .collect();

        if let Some(opened) = super::opens_of(does) {
            ui.add_space(look::TIGHT);

            if ui.button(opened).clicked() {
                opens(self.bench, does);
            }
        }

        if !ways.is_empty() {
            ui.add_space(look::TIGHT);
            title(ui, "Goes on");
        }

        for way in ways {
            let label = look::spoken(&said_of_a_way(&self.bench.speaking, does, &way));

            let Some(to) = does.way_mut(&way) else {
                continue;
            };
            let held = to.as_ref().map_or("", Id::as_str);

            let led = row_called(
                ui,
                (&label, &format!("{label}, it goes on to")),
                self.wide,
                |ui| chosen_among(ui, &way.name(), held, &nodes, ENDS),
            );

            if let Some(led) = led {
                *to = Id::new(&led);
            }
        }
    }
}

fn what_begins(what: &str) -> String {
    let mut letters = what.chars();

    letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(letters)
        .collect()
}

fn a_line(ui: &mut Ui, (at, said): (usize, &str), is_stood_on: bool) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::click());
    let marked = if is_stood_on {
        Marked::Foremost
    } else {
        Marked::Not
    };

    look::band(ui, &response, marked);
    look::named(ui, &response, &format!("Line {}, {said}", at + 1));

    let is_short = look::name(
        ui,
        rect.shrink2(vec2(look::PAD, 0.0)),
        said,
        if is_stood_on {
            look::BRIGHT
        } else {
            look::TEXT
        },
    );
    let is_clicked = response.clicked();

    if is_short {
        response.on_hover_text(said);
    }

    is_clicked
}
