pub use accesskit::{ActionRequest, TreeUpdate};
use laurus_core::{Asking, Reading};

pub trait Reader {
    fn is_listening(&self) -> bool;

    fn reads(&mut self, reading: Reading);

    fn reads_a_tree(&mut self, tree: TreeUpdate);

    fn has_the_keyboard(&mut self, has: bool);

    fn take_what_is_asked(&mut self) -> Vec<Asking>;

    fn take_what_is_asked_of_the_tree(&mut self) -> Vec<ActionRequest>;
}
