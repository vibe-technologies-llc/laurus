use accesskit::Uuid;
pub use accesskit::{ActionRequest, TreeId, TreeUpdate};
use laurus_core::{Asking, Reading};

pub const WHAT_IS_PLAYED: TreeId =
    TreeId(Uuid::from_u128(0x802c_91ab_a431_4ad0_b0c0_5d93_d801_b670));

#[derive(Clone, Debug, PartialEq)]
pub struct Trees {
    pub whole: TreeUpdate,
    pub within: Option<TreeUpdate>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub corner: [f64; 2],
    pub scale: f64,
}

pub trait Reader {
    fn is_listening(&self) -> bool;

    fn reads(&mut self, reading: Reading);

    fn reads_trees(&mut self, trees: Trees);

    fn has_the_keyboard(&mut self, has: bool);

    fn take_what_is_asked(&mut self) -> Vec<Asking>;

    fn take_what_is_asked_of_the_tree(&mut self) -> Vec<ActionRequest>;
}
