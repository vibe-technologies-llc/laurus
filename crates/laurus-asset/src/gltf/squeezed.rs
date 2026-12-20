mod attributes;
mod indices;
mod sifted;

use serde::Deserialize;

use crate::gltf::data::MOST_OUT_OF_A_BYTE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Mode {
    Attributes,
    Triangles,
    Indices,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Filter {
    #[default]
    None,
    Octahedral,
    Quaternion,
    Exponential,
    Color,
}

#[derive(Clone, Copy, Debug)]
pub struct Squeezed<'a> {
    pub bytes: &'a [u8],
    pub stride: usize,
    pub count: usize,
    pub mode: Mode,
    pub filter: Filter,
}

impl Squeezed<'_> {
    fn may_hold_so_much(&self) -> bool {
        let most = self.bytes.len().saturating_mul(MOST_OUT_OF_A_BYTE);

        self.count
            .checked_mul(self.stride)
            .is_some_and(|bytes| bytes <= most)
    }

    pub fn unpacked(&self) -> Option<Vec<u8>> {
        if !self.may_hold_so_much() {
            return None;
        }

        match (self.mode, self.filter) {
            (Mode::Attributes, filter) => {
                let mut whole = attributes::unpacked(self.bytes, self.count, self.stride)?;

                sifted::through(&mut whole, self.stride, filter)?;

                Some(whole)
            }

            (Mode::Triangles, Filter::None) => {
                indices::narrowed(&indices::triangles(self.bytes, self.count)?, self.stride)
            }

            (Mode::Indices, Filter::None) => {
                indices::narrowed(&indices::sequence(self.bytes, self.count)?, self.stride)
            }

            _ => None,
        }
    }
}

#[cfg(test)]
pub mod tests;
