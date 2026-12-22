use egui::{
    Id,
    accesskit::{Node, NodeId, Role},
};
use laurus_platform::{ActionRequest, Placed, TreeUpdate, Trees, WHAT_IS_PLAYED};
use laurus_runtime::{Overheard, Stage};

const NAMED: &str = "The game that plays";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    pub canvas: Id,
    pub placed: Placed,
    pub has_the_keys: bool,
}

pub fn asked_of_it(asked: &mut Option<Vec<ActionRequest>>) -> Vec<ActionRequest> {
    asked
        .iter_mut()
        .flat_map(|asked| asked.extract_if(.., |request| request.target_tree == WHAT_IS_PLAYED))
        .collect()
}

fn grafted_under(whole: &mut TreeUpdate, canvas: NodeId) -> Option<NodeId> {
    let graft = Id::unique(NAMED).accesskit_id();
    let (_, view) = whole.nodes.iter_mut().find(|(id, _)| *id == canvas)?;
    let mut node = Node::new(Role::Group);

    view.push_child(graft);
    node.set_tree_id(WHAT_IS_PLAYED);
    whole.nodes.push((graft, node));

    Some(graft)
}

pub fn told_under_the_view(
    mut whole: TreeUpdate,
    overheard: &mut Overheard,
    stage: &Stage,
    under: Under,
) -> Trees {
    let within = grafted_under(&mut whole, under.canvas.accesskit_id()).map(|graft| {
        if under.has_the_keys {
            whole.focus = graft;
        }

        overheard.reads(stage, NAMED, under.placed)
    });

    Trees { whole, within }
}
