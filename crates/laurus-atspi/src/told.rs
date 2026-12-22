use accesskit::{
    Action, ActionData, ActionRequest, Affine, Live, Node, NodeId, Rect, Role, TextDirection,
    TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use laurus_core::{Asking, Asks, Is, Read, ReadId, Reading, Typed};
use laurus_platform::Placed;

pub const WINDOW: NodeId = NodeId(0);
const WHOLE: f64 = 100.0;

const fn node_of(id: ReadId) -> NodeId {
    NodeId(id.0)
}

const fn run_of(id: ReadId) -> NodeId {
    NodeId(!id.0)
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
        Is::List => Role::List,
        Is::Words => Role::Label,
        Is::Picture => Role::Image,
        Is::Filled { .. } => Role::Meter,
        Is::Button => Role::Button,
        Is::Tick { .. } => Role::CheckBox,
        Is::Tab { .. } => Role::Tab,
        Is::Slider(_) => Role::Slider,
        Is::Field(Typed {
            is_secret: true, ..
        }) => Role::PasswordInput,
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

        Is::Filled { share } => {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(WHOLE);
            node.set_numeric_value(share.clamp(0.0, 1.0) * WHOLE);

            if !part.says.is_empty() {
                node.set_description(part.says.as_str());
            }
        }

        Is::Button => node.add_action(Action::Click),

        Is::Tick { is_ticked } => {
            node.set_toggled(Toggled::from(*is_ticked));
            node.add_action(Action::Click);
        }

        Is::Tab { is_open } => {
            node.set_selected(*is_open);
            node.add_action(Action::Click);
        }

        Is::Slider(slid) => {
            node.set_numeric_value(slid.at);
            node.set_min_numeric_value(slid.least);
            node.set_max_numeric_value(slid.most);
            node.set_numeric_value_step(slid.step);

            if !part.says.is_empty() {
                node.set_description(part.says.as_str());
            }

            for action in [Action::SetValue, Action::Increment, Action::Decrement] {
                node.add_action(action);
            }
        }

        Is::Field(typed) => {
            let run = run_of(part.id);
            let [anchor, focus] = typed.chosen.map(|byte| TextPosition {
                node: run,
                character_index: letters_before(&part.says, byte),
            });

            if !typed.hint.is_empty() {
                node.set_placeholder(typed.hint.as_str());
            }

            node.set_value(part.says.as_str());
            node.set_children(vec![run]);
            node.set_text_selection(TextSelection { anchor, focus });
            node.add_action(Action::Click);
            node.add_action(Action::SetValue);
        }
    }

    if is_stood_on(&part.is) {
        node.add_action(Action::Focus);
    }

    node
}

const fn is_stood_on(is: &Is) -> bool {
    matches!(
        is,
        Is::Button | Is::Tick { .. } | Is::Tab { .. } | Is::Slider(_) | Is::Field(_)
    )
}

fn run(part: &Read, runs: TextDirection) -> Node {
    let mut run = Node::new(Role::TextRun);
    let lengths: Vec<u8> = part
        .says
        .chars()
        .map(|letter| letter.len_utf8() as u8)
        .collect();

    run.set_value(part.says.as_str());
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
            nodes.push((run_of(part.id), run(part, runs)));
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
