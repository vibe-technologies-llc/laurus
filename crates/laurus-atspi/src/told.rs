use std::{collections::BTreeSet, iter};

use accesskit::{
    Action, ActionData, ActionRequest, Affine, Live, Node, NodeId, Rect, Role, TextDirection,
    TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use laurus_core::{Asking, Asks, Is, Read, ReadId, Reading, Typed};
use laurus_platform::Placed;

pub const WINDOW: NodeId = NodeId(0);
const WHOLE: f64 = 100.0;
const ABOVE_AN_ENTITY: u32 = 40;
const MOST_RUNS_OF_A_FIELD: usize = 1 << (63 - ABOVE_AN_ENTITY);

const fn node_of(id: ReadId) -> NodeId {
    NodeId(id.0)
}

const fn run_of(id: ReadId, line: usize) -> NodeId {
    NodeId(!id.0 ^ (line as u64) << ABOVE_AN_ENTITY)
}

fn lines_of(part: &Read) -> Vec<&str> {
    let says = part.says.as_str();

    let Is::Field(Typed {
        is_of_lines: true,
        rows_begin,
        ..
    }) = &part.is
    else {
        return vec![says];
    };

    let wraps = rows_begin
        .iter()
        .copied()
        .filter(|at| (1..says.len()).contains(at) && says.is_char_boundary(*at));
    let breaks = says.match_indices('\n').map(|(at, _)| at + 1);

    let begin: BTreeSet<usize> = wraps.chain(breaks).collect();

    let starts = iter::once(0).chain(begin.iter().copied().take(MOST_RUNS_OF_A_FIELD - 1));
    let ends = starts.clone().skip(1).chain(iter::once(says.len()));

    starts.zip(ends).map(|(from, to)| &says[from..to]).collect()
}

fn stands_at(part: &Read, lines: &[&str], byte: usize) -> TextPosition {
    let mut begins = 0;
    let mut line = 0;

    for (at, says) in lines.iter().enumerate().take(lines.len() - 1) {
        if byte < begins + says.len() {
            break;
        }

        begins += says.len();
        line = at + 1;
    }

    TextPosition {
        node: run_of(part.id, line),
        character_index: letters_before(lines[line], byte.saturating_sub(begins)),
    }
}

fn letters_before(says: &str, byte: usize) -> usize {
    says.char_indices().take_while(|(at, _)| *at < byte).count()
}

fn in_one(name: &str, says: &str) -> String {
    match (name.is_empty(), says.is_empty()) {
        (true, _) => says.to_owned(),
        (_, true) => name.to_owned(),
        (false, false) => format!("{name}: {says}"),
    }
}

fn role(is: &Is) -> Role {
    match is {
        Is::Group => Role::Group,
        Is::Dialog => Role::Dialog,
        Is::List => Role::List,
        Is::Words => Role::Label,
        Is::Picture => Role::Image,
        Is::Filled { .. } => Role::Meter,
        Is::Button => Role::Button,
        Is::Tick { .. } => Role::CheckBox,
        Is::Tab { .. } => Role::Tab,
        Is::Option {
            is_in_a_list: true, ..
        } => Role::ListBoxOption,
        Is::Option { .. } => Role::RadioButton,
        Is::Opens { .. } => Role::ComboBox,
        Is::Place { .. } => Role::Button,
        Is::Slider(_) => Role::Slider,
        Is::Field(Typed {
            is_secret: true, ..
        }) => Role::PasswordInput,
        Is::Field(Typed {
            is_of_lines: true, ..
        }) => Role::MultilineTextInput,
        Is::Field(_) => Role::TextInput,
    }
}

fn has_a_value_of_its_own(is: &Is) -> bool {
    matches!(is, Is::Slider(_) | Is::Field(_) | Is::Filled { .. })
}

fn told(part: &Read, goes_on_being_stood_on: bool) -> Node {
    let mut node = Node::new(role(&part.is));

    let [left, top] = part.at.map(f64::from);
    let [wide, high] = part.size.map(f64::from);

    node.set_bounds(Rect::new(left, top, left + wide, top + high));
    node.set_children(part.holds.iter().copied().map(node_of).collect::<Vec<_>>());

    if matches!(part.is, Is::Words) {
        node.set_value(in_one(&part.name, &part.says));
    } else if has_a_value_of_its_own(&part.is) {
        node.set_label(part.name.as_str());
    } else {
        node.set_label(in_one(&part.name, &part.says));
    }

    let its_words_are_what_it_is_set_to =
        !part.says.is_empty() && !has_a_value_of_its_own(&part.is);

    if part.speaks_up || goes_on_being_stood_on && its_words_are_what_it_is_set_to {
        node.set_live(Live::Polite);
    }

    match &part.is {
        Is::Group | Is::List | Is::Words | Is::Picture => {}

        Is::Dialog => node.set_modal(),

        Is::Filled { share } => {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(WHOLE);
            node.set_numeric_value(share.clamp(0.0, 1.0) * WHOLE);
        }

        Is::Button if part.is_off => {}
        Is::Button => node.add_action(Action::Click),

        Is::Tick { is_ticked } => {
            node.set_toggled(Toggled::from(*is_ticked));
            node.add_action(Action::Click);
        }

        Is::Tab { is_open: is_chosen }
        | Is::Option {
            is_chosen,
            is_in_a_list: true,
        } => {
            node.set_selected(*is_chosen);
            node.add_action(Action::Click);
        }

        Is::Option { is_chosen, .. } => {
            node.set_toggled(Toggled::from(*is_chosen));
            node.add_action(Action::Click);
        }

        Is::Opens { is_open } => {
            node.set_expanded(*is_open);
            node.add_action(Action::Click);
        }

        Is::Place { takes } => {
            if *takes == Some(false) {
                node.set_disabled();
            }

            node.add_action(Action::Click);
        }

        Is::Slider(slid) => {
            node.set_numeric_value(slid.at);
            node.set_min_numeric_value(slid.least);
            node.set_max_numeric_value(slid.most);
            node.set_numeric_value_step(slid.step);

            for action in [Action::SetValue, Action::Increment, Action::Decrement] {
                node.add_action(action);
            }
        }

        Is::Field(typed) => {
            let lines = lines_of(part);
            let [anchor, focus] = typed.chosen.map(|byte| stands_at(part, &lines, byte));
            let runs = (0..lines.len()).map(|line| run_of(part.id, line));

            if !typed.hint.is_empty() {
                node.set_placeholder(typed.hint.as_str());
            }

            node.set_value(part.says.as_str());
            node.set_children(runs.collect::<Vec<_>>());
            node.set_text_selection(TextSelection { anchor, focus });
            node.add_action(Action::Click);
            node.add_action(Action::SetValue);
        }
    }

    let described = described(part);

    if !described.is_empty() {
        node.set_description(described);
    }

    if part.is_off {
        node.set_disabled();

        for action in [
            Action::Click,
            Action::SetValue,
            Action::Increment,
            Action::Decrement,
        ] {
            node.remove_action(action);
        }
    }

    if is_stood_on(&part.is) && !part.is_off {
        node.add_action(Action::Focus);
    }

    node
}

fn described(part: &Read) -> String {
    let says = match part.is {
        Is::Filled { .. } | Is::Slider(_) => part.says.as_str(),
        _ => "",
    };

    [says, &part.described]
        .into_iter()
        .filter(|words| !words.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

const fn is_stood_on(is: &Is) -> bool {
    !matches!(
        is,
        Is::Group | Is::Dialog | Is::List | Is::Words | Is::Picture | Is::Filled { .. }
    )
}

fn run(says: &str, runs: TextDirection) -> Node {
    let mut run = Node::new(Role::TextRun);
    let lengths: Vec<u8> = says.chars().map(|letter| letter.len_utf8() as u8).collect();

    run.set_value(says);
    run.set_character_lengths(lengths);
    run.set_text_direction(runs);

    run
}

pub fn tree_of(reading: &Reading, stood_on_before: Option<ReadId>) -> TreeUpdate {
    let runs = if reading.runs_left {
        TextDirection::RightToLeft
    } else {
        TextDirection::LeftToRight
    };
    let [wide, high] = reading.size.map(f64::from);

    let mut window = Node::new(Role::Window);

    window.set_label(reading.title.as_str());
    window.set_bounds(Rect::new(0.0, 0.0, wide, high));
    window.set_children(
        reading
            .tops
            .iter()
            .copied()
            .map(node_of)
            .collect::<Vec<_>>(),
    );
    window.set_text_direction(runs);

    if !reading.language.is_empty() {
        window.set_language(reading.language.as_str());
    }

    let mut nodes = vec![(WINDOW, window)];

    for part in &reading.parts {
        let goes_on_being_stood_on =
            reading.stands_on == Some(part.id) && stood_on_before == Some(part.id);

        nodes.push((node_of(part.id), told(part, goes_on_being_stood_on)));

        if matches!(part.is, Is::Field(_)) {
            let lines = lines_of(part).into_iter().enumerate();

            nodes.extend(lines.map(|(line, says)| (run_of(part.id, line), run(says, runs))));
        }
    }

    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(WINDOW)),
        tree_id: TreeId::ROOT,
        focus: reading.stands_on.map_or(WINDOW, node_of),
    }
}

pub fn tree_within(
    reading: &Reading,
    stood_on_before: Option<ReadId>,
    tree_id: TreeId,
    placed: Placed,
) -> TreeUpdate {
    let mut told = TreeUpdate {
        tree_id,
        ..tree_of(reading, stood_on_before)
    };

    if let Some((_, whole)) = told.nodes.first_mut() {
        whole.set_role(Role::Group);
        whole.set_transform(
            Affine::translate(<(f64, f64)>::from(placed.corner)) * Affine::scale(placed.scale),
        );
    }

    told
}

pub fn asked_by(request: ActionRequest) -> Option<Asking> {
    if request.target_node == WINDOW {
        return None;
    }

    let what = match (request.action, request.data) {
        (Action::Click, _) => Asks::ChoosesIt,
        (Action::Focus | Action::ScrollIntoView, _) => Asks::StandsOnIt,
        (Action::Increment, _) => Asks::TakesAStep { is_more: true },
        (Action::Decrement, _) => Asks::TakesAStep { is_more: false },

        (Action::SetValue, Some(ActionData::NumericValue(to))) if to.is_finite() => {
            Asks::SetsItTo(to)
        }

        (Action::SetValue, Some(ActionData::Value(says))) => Asks::Writes(says.into()),
        _ => return None,
    };

    Some(Asking {
        of: ReadId(request.target_node.0),
        what,
    })
}

#[cfg(test)]
mod tests;
