use accesskit::{TreeId, TreeUpdate};
use laurus_platform::Trees;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Whole,
    Within {
        is_yet_to_be_stood_in: bool,
    },
    StandsWithin,
}

#[derive(Debug, Default)]
pub struct Grafting {
    holds_what_is_within: bool,
}

fn stands_within(trees: &Trees) -> bool {
    let grafted = trees
        .whole
        .nodes
        .iter()
        .find(|(id, _)| *id == trees.whole.focus)
        .and_then(|(_, node)| node.tree_id());

    grafted.is_some() && grafted == trees.within.as_ref().map(|within| within.tree_id)
}

impl Grafting {
    pub const fn begins_anew(&mut self) {
        self.holds_what_is_within = false;
    }

    pub fn tells(&mut self, trees: &Trees, turn: Turn) -> (TreeUpdate, Option<Turn>) {
        match (turn, &trees.within) {
            (
                Turn::Within {
                    is_yet_to_be_stood_in,
                },
                Some(within),
            ) => {
                self.holds_what_is_within = true;

                (
                    within.clone(),
                    is_yet_to_be_stood_in.then_some(Turn::StandsWithin),
                )
            }

            (Turn::StandsWithin, _) => (
                TreeUpdate {
                    nodes: Vec::new(),
                    tree: None,
                    tree_id: TreeId::ROOT,
                    focus: trees.whole.focus,
                },
                None,
            ),

            (Turn::Whole | Turn::Within { .. }, within) => {
                let mut whole = trees.whole.clone();
                let is_yet_to_be_stood_in = stands_within(trees) && !self.holds_what_is_within;

                if is_yet_to_be_stood_in && let Some(tree) = &whole.tree {
                    whole.focus = tree.root;
                }

                self.holds_what_is_within &= within.is_some();

                (
                    whole,
                    within.as_ref().map(|_| Turn::Within {
                        is_yet_to_be_stood_in,
                    }),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate, Uuid};
    use laurus_platform::Trees;

    use super::{Grafting, Turn};

    const WINDOW: NodeId = NodeId(1);
    const GRAFT: NodeId = NodeId(2);
    const BUTTON: NodeId = NodeId(3);
    const PLAYED: TreeId = TreeId(Uuid::from_u128(7));

    fn trees(focus: NodeId) -> Trees {
        let mut window = Node::new(Role::Window);
        let mut graft = Node::new(Role::Group);

        window.set_children(vec![GRAFT]);
        graft.set_tree_id(PLAYED);

        Trees {
            whole: TreeUpdate {
                nodes: vec![(WINDOW, window), (GRAFT, graft)],
                tree: Some(TreeInfo::new(WINDOW)),
                tree_id: TreeId::ROOT,
                focus,
            },
            within: Some(TreeUpdate {
                nodes: vec![(BUTTON, Node::new(Role::Button))],
                tree: Some(TreeInfo::new(BUTTON)),
                tree_id: PLAYED,
                focus: BUTTON,
            }),
        }
    }

    fn told(grafting: &mut Grafting, trees: &Trees) -> Vec<(TreeId, NodeId)> {
        let mut told = Vec::new();
        let mut next = Some(Turn::default());

        while let Some(turn) = next {
            let (tree, after) = grafting.tells(trees, turn);

            told.push((tree.tree_id, tree.focus));
            next = after;
        }

        told
    }

    #[test]
    fn what_is_within_is_stood_in_only_once_it_has_been_told() {
        let mut grafting = Grafting::default();
        let first = [
            (TreeId::ROOT, WINDOW),
            (PLAYED, BUTTON),
            (TreeId::ROOT, GRAFT),
        ];
        let after = [(TreeId::ROOT, GRAFT), (PLAYED, BUTTON)];

        assert_eq!(told(&mut grafting, &trees(GRAFT)), first);
        assert_eq!(told(&mut grafting, &trees(GRAFT)), after);

        grafting.begins_anew();

        assert_eq!(told(&mut grafting, &trees(GRAFT)), first);
    }

    #[test]
    fn what_is_gone_from_within_is_told_from_the_beginning_when_it_comes_again() {
        let mut grafting = Grafting::default();
        let gone = Trees {
            within: None,
            ..trees(WINDOW)
        };

        assert_eq!(
            told(&mut grafting, &trees(WINDOW)),
            [(TreeId::ROOT, WINDOW), (PLAYED, BUTTON)]
        );
        assert_eq!(told(&mut grafting, &gone), [(TreeId::ROOT, WINDOW)]);
        assert_eq!(told(&mut grafting, &trees(GRAFT)).len(), 3);
    }
}
