use laurus_core::{Asking, Reading};

pub trait Reader {
    fn is_listening(&self) -> bool;

    fn reads(&mut self, reading: Reading);

    fn has_the_keyboard(&mut self, has: bool);

    fn take_what_is_asked(&mut self) -> Vec<Asking>;
}
