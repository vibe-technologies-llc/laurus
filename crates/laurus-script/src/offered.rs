use crate::{
    handle::{Member, Way},
    hook::Hook,
    reading::{Function, Of, Reached, Read, word_before},
    scripting::{Scripting, hook_written},
    token::{ME, Sort},
    verb::{Takes, Verb},
};

const MOST_OFFERED: usize = 256;
const INDENT: &str = "    ";
const FN: &str = "fn";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub label: String,
    pub insert: String,
    pub caret: usize,
    pub detail: String,
    pub sort: Sort,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    pub from: usize,
    pub offers: Vec<Offer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub name: String,
    pub takes: Vec<String>,
    pub gives: Option<String>,
    pub argument: usize,
    pub says: String,
}

fn called(name: &str, takes: &[(&str, Takes)]) -> (String, usize) {
    let insert = format!("{name}()");
    let caret = if takes.is_empty() {
        insert.len()
    } else {
        name.len() + 1
    };

    (insert, caret)
}

fn written_takes(takes: &[(&str, Takes)]) -> String {
    takes
        .iter()
        .map(|(name, takes)| format!("{name}: {takes}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn hooks_offered(hook: Hook, with_fn: bool) -> impl Iterator<Item = Offer> {
    hook_written(hook)
        .into_iter()
        .map(move |written| hook_offered(hook, written, with_fn))
}

fn hook_offered(hook: Hook, written: String, with_fn: bool) -> Offer {
    let head = if with_fn {
        written.clone()
    } else {
        written.trim_start_matches("fn ").to_owned()
    };
    let opened = format!("{head} {{\n{INDENT}");

    Offer {
        label: hook.name().to_owned(),
        caret: opened.len(),
        insert: format!("{opened}\n}}"),
        detail: written,
        sort: Sort::Hook,
    }
}

fn member_offered(member: &Member) -> Offer {
    let (insert, caret, detail) = match member.way {
        Way::Called => {
            let (insert, caret) = called(member.name, member.takes);

            (
                insert,
                caret,
                format!("({}) gives {}", written_takes(member.takes), member.gives),
            )
        }

        _ => (
            member.name.to_owned(),
            member.name.len(),
            member.gives.to_string(),
        ),
    };

    Offer {
        label: member.name.to_owned(),
        insert,
        caret,
        detail,
        sort: Sort::Handle,
    }
}

fn function_offered(function: &Function<'_>) -> Offer {
    let insert = format!("{}()", function.name);
    let takes = function.takes.len();

    Offer {
        label: function.name.to_owned(),
        caret: if takes == 0 {
            insert.len()
        } else {
            function.name.len() + 1
        },
        insert,
        detail: format!("a function of {}, taking {takes}", function.home()),
        sort: Sort::Name,
    }
}

fn after_a_dot(read: &Read<'_>, dot: usize, is_begun: bool) -> Vec<Offer> {
    let of = read.of_what_is_before(dot);
    let may_be_an_entity = matches!(of, None | Some(Of::Entity));

    let mut offers = of.map(|of| members_of(read, of)).unwrap_or_default();

    if may_be_an_entity {
        offers.extend(
            read.functions_reached()
                .filter(|function| {
                    function.is_of_what_it_is_called_on
                        && read.scripting.hook_named(function.name).is_none()
                })
                .map(|function| function_offered(&function)),
        );
    }

    if of.is_some() || is_begun {
        offers.extend(verbs_after_a_dot(read, of));
    }

    offers
}

fn verbs_after_a_dot(read: &Read<'_>, of: Option<Of>) -> Vec<Offer> {
    read.scripting
        .verb_names()
        .into_iter()
        .filter_map(|name| {
            let verb = read.verbs_by_a_dot(of, name).into_iter().next()?;
            let takes = verb.takes.get(1..)?;
            let (insert, caret) = called(name, takes);

            Some(Offer {
                label: name.to_owned(),
                insert,
                caret,
                detail: format!("({}) gives {}", written_takes(takes), verb.gives),
                sort: Sort::Verb,
            })
        })
        .collect()
}

fn hint_of_verbs(mut verbs: Vec<&Verb>, leading: usize, argument: usize) -> Option<Hint> {
    verbs.sort_by_key(|verb| verb.takes.len());

    let verb = verbs
        .iter()
        .find(|verb| verb.takes.len() > argument + leading)
        .or_else(|| verbs.last())?;

    Some(Hint {
        name: verb.name.to_owned(),
        takes: verb
            .takes
            .iter()
            .skip(leading)
            .map(|(name, takes)| format!("{name}: {takes}"))
            .collect(),
        gives: Some(verb.gives.to_string()),
        argument,
        says: verb.says.to_owned(),
    })
}

fn hinted_as(functions: Vec<Function<'_>>, argument: usize) -> Option<Hint> {
    let mut functions = functions;

    functions.sort_by_key(|function| function.takes.len());

    let place = functions
        .iter()
        .position(|function| function.takes.len() > argument)
        .or(functions.len().checked_sub(1))?;
    let function = functions.swap_remove(place);

    Some(Hint {
        name: function.name.to_owned(),
        says: format!("A function of {}", function.home()),
        takes: function.takes,
        gives: None,
        argument,
    })
}

fn members_of(read: &Read<'_>, of: Of) -> Vec<Offer> {
    let scripting = read.scripting;
    let of_handle = |name: &str| {
        scripting
            .handle_named(name)
            .into_iter()
            .flat_map(|handle| handle.members)
            .filter(|member| matches!(member.way, Way::Read | Way::ReadAndSet | Way::Called))
            .map(member_offered)
            .collect::<Vec<_>>()
    };

    match of {
        Of::Entity => {
            let mut offers = of_handle("entity");

            offers.extend(scripting.parts.iter().map(|part| Offer {
                label: part.name.to_owned(),
                insert: part.name.to_owned(),
                caret: part.name.len(),
                detail: "a part".to_owned(),
                sort: Sort::Part,
            }));

            offers
        }

        Of::Vector => of_handle("vector"),
        Of::List(_) => Vec::new(),

        Of::Part(part) => fields_of(scripting, part, false),
    }
}

fn fields_of(scripting: &Scripting, part: &str, in_a_table: bool) -> Vec<Offer> {
    scripting
        .part_named(part)
        .into_iter()
        .flat_map(|part| part.fields)
        .map(|field| {
            let insert = if in_a_table {
                format!("{}: ", field.name)
            } else {
                field.name.to_owned()
            };

            Offer {
                label: field.name.to_owned(),
                caret: insert.len(),
                insert,
                detail: field.kind.to_string(),
                sort: Sort::Part,
            }
        })
        .collect()
}

fn part_of_the_table_around(read: &Read<'_>, caret: usize) -> Option<&'static str> {
    let mut deep = 0_usize;
    let before = read.last_before(caret)?;

    for at in (0..=before).rev() {
        match read.said(at) {
            "}" => deep += 1,

            "{" | "${" if deep > 0 => deep -= 1,

            "{" => {
                let is_a_table = at >= 4
                    && read.said(at - 1) == "#"
                    && read.said(at - 2) == "="
                    && read.sort(at - 3) == Some(Sort::Part)
                    && read.is_a_dot(at - 4);

                return is_a_table
                    .then(|| read.scripting.part_named(read.said(at - 3)))
                    .flatten()
                    .map(|part| part.name);
            }

            "${" => return None,
            _ => {}
        }
    }

    None
}

fn anywhere(read: &Read<'_>, from: usize) -> Vec<Offer> {
    let scripting = read.scripting;
    let mut offers = Vec::new();

    for name in scripting.verb_names() {
        let Some(verb) = scripting.verbs_named(name).next() else {
            continue;
        };
        let (insert, caret) = called(name, verb.takes);

        offers.push(Offer {
            label: name.to_owned(),
            insert,
            caret,
            detail: format!("({}) gives {}", written_takes(verb.takes), verb.gives),
            sort: Sort::Verb,
        });
    }

    for handle in &scripting.handles {
        for made in handle.members.iter().filter(|made| made.way == Way::Made) {
            let (insert, caret) = called(made.name, made.takes);

            offers.push(Offer {
                label: made.name.to_owned(),
                insert,
                caret,
                detail: format!("({}) gives {}", written_takes(made.takes), made.gives),
                sort: Sort::Verb,
            });
        }
    }

    if read.function_around(from).is_some() {
        offers.push(Offer {
            label: ME.to_owned(),
            insert: ME.to_owned(),
            caret: ME.len(),
            detail: "the entity this script is of".to_owned(),
            sort: Sort::Handle,
        });
    }

    offers.extend(
        read.functions_reached()
            .filter(|function| scripting.hook_named(function.name).is_none())
            .map(|function| function_offered(&function)),
    );

    for defined in read.variables_seen_from(from) {
        if !offers.iter().any(|offer| offer.label == defined.name) {
            offers.push(Offer {
                label: defined.name.clone(),
                insert: defined.name.clone(),
                caret: defined.name.len(),
                detail: "a variable".to_owned(),
                sort: Sort::Name,
            });
        }
    }

    if read.depth_at(from) == 0 {
        offers.extend(
            scripting
                .hooks
                .iter()
                .filter(|hook| read.function_named(hook.name()).is_none())
                .flat_map(|hook| hooks_offered(*hook, true)),
        );
    }

    offers
}

pub fn offered(read: &Read<'_>, caret: usize) -> Offers {
    let (scripting, source) = (read.scripting, read.source);
    let caret = source.floor_char_boundary(caret);

    let from = word_before(source, caret);

    let word = &source[from..caret];

    let nothing = Offers {
        from,
        offers: Vec::new(),
    };

    if read.is_in_words(from) || word.starts_with(|letter: char| letter.is_ascii_digit()) {
        return nothing;
    }

    let before = read.last_before(from);

    let offers = match before {
        Some(dot) if read.is_a_dot(dot) => after_a_dot(read, dot, !word.is_empty()),

        Some(at) if read.sort(at) == Some(Sort::Keyword) && read.said(at) == FN => {
            if read.depth_at(from) == 0 {
                scripting
                    .hooks
                    .iter()
                    .filter(|hook| read.function_named(hook.name()).is_none())
                    .flat_map(|hook| hooks_offered(*hook, false))
                    .collect()
            } else {
                Vec::new()
            }
        }

        _ if word.is_empty() => Vec::new(),

        _ => match part_of_the_table_around(read, from) {
            Some(part) => fields_of(scripting, part, true),
            None => anywhere(read, from),
        },
    };

    let lowered = word.to_lowercase();
    let mut offers: Vec<Offer> = offers
        .into_iter()
        .filter(|offer| offer.label.to_lowercase().starts_with(&lowered))
        .filter(|offer| offer.label != word || offer.insert != word)
        .collect();

    offers.sort_by(|one, other| {
        let exactly = |offer: &Offer| !offer.label.starts_with(word);

        (exactly(one), &one.label).cmp(&(exactly(other), &other.label))
    });
    offers.dedup_by(|one, other| {
        one.label == other.label && one.insert == other.insert && one.detail == other.detail
    });
    offers.truncate(MOST_OFFERED);

    Offers { from, offers }
}

pub fn hint_at(read: &Read<'_>, caret: usize) -> Option<Hint> {
    let scripting = read.scripting;
    let caret = read.source.floor_char_boundary(caret);

    let last = read.last_before(caret)?;

    if read.is_in_words(caret) {
        return None;
    }

    let mut deep = 0_usize;
    let mut argument = 0;
    let mut opens = None;

    for at in (0..=last).rev() {
        match read.said(at) {
            ")" | "]" | "}" => deep += 1,
            "(" | "[" | "{" | "${" if deep > 0 => deep -= 1,

            "(" => {
                opens = Some(at);
                break;
            }

            "," if deep == 0 => argument += 1,
            "[" | "{" | "${" | ";" if deep == 0 => return None,
            _ => {}
        }
    }

    let called = opens?.checked_sub(1)?;
    let name = read.said(called);

    let is_after_a_dot = called > 0 && read.is_a_dot(called - 1);
    let by_a_dot = read.verbs_called_on_what_is_before(called);
    let given = read.given_at(called);

    let functions = read
        .functions_reached()
        .filter(|function| function.name == name)
        .filter(|function| {
            let takes = function.takes.len();

            by_a_dot.is_empty() || takes > argument || given == Some(takes)
        })
        .collect();

    if let Some(hint) = hinted_as(functions, argument) {
        return Some(hint);
    }

    if is_after_a_dot {
        let member = read
            .of_what_is_before(called - 1)
            .and_then(|object| read.reached(object, name));
        let Some(Reached::Member(_, member)) = member else {
            return hint_of_verbs(by_a_dot, 1, argument);
        };

        return (member.way == Way::Called).then(|| Hint {
            name: name.to_owned(),
            takes: member
                .takes
                .iter()
                .map(|(name, takes)| format!("{name}: {takes}"))
                .collect(),
            gives: Some(member.gives.to_string()),
            argument,
            says: member.says.to_owned(),
        });
    }

    if let Some((_, made)) = read.made_named(name) {
        return Some(Hint {
            name: name.to_owned(),
            takes: made
                .takes
                .iter()
                .map(|(name, takes)| format!("{name}: {takes}"))
                .collect(),
            gives: Some(made.gives.to_string()),
            argument,
            says: made.says.to_owned(),
        });
    }

    hint_of_verbs(scripting.verbs_named(name).collect(), 0, argument)
}
