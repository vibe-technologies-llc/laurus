use std::ops::Range;

use super::Model;
use crate::{
    error::Result,
    packed::{Reader, Writer},
    rig::read_name,
};

const CALLED_BY_ITS_NUMBER: &str = "material";

pub fn write_slots(writer: &mut Writer, slots: &[String]) {
    writer.each(slots, |writer, name| writer.bytes(name.as_bytes()));
}

pub fn read_slots(reader: &mut Reader<'_>) -> Result<Vec<String>> {
    reader.each(read_name)
}

impl Model {
    pub fn slot(&self, material: usize) -> String {
        match self.slots.get(material) {
            Some(name) if !name.is_empty() => name.clone(),
            _ => format!("{CALLED_BY_ITS_NUMBER} {}", material + 1),
        }
    }

    pub fn slots_of_its_own(&self) -> Range<usize> {
        if self.slots.is_empty() {
            0..self.materials.len()
        } else {
            0..self.slots.len()
        }
    }
}
