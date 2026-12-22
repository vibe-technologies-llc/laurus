use laurus_platform::Size;
use laurus_vk::{Canvas, Format, Pipeline, Texture};

use crate::{
    error::Result,
    projector::Projected,
    shaders::{Screened, screened},
};

pub(crate) const FOOTAGE: Format = Format::FourHalves;

#[derive(Default)]
pub struct Footage {
    shown: Option<Texture>,
}

impl Footage {
    pub fn put(&mut self, still: Projected) {
        self.shown = Some(still.into_texture());
    }

    pub fn let_go(&mut self) {
        self.shown = None;
    }

    pub fn size(&self) -> Option<Size> {
        self.shown.as_ref().map(Texture::size)
    }

    pub(crate) fn screened(&self, on: Size) -> Screened {
        let Some(texture) = &self.shown else {
            return Screened {
                covers: [1.0; 2],
                slot: 0,
                is_there: 0,
            };
        };

        Screened {
            covers: covered(texture.size(), on),
            slot: texture.slot(),
            is_there: 1,
        }
    }
}

pub(crate) fn covered(size: Size, on: Size) -> [f32; 2] {
    let aspect = |size: Size| size.width.max(1) as f32 / size.height.max(1) as f32;

    let shown = aspect(size);
    let screen = aspect(on);

    if shown >= screen {
        [1.0, screen / shown]
    } else {
        [shown / screen, 1.0]
    }
}

pub(crate) fn screened_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &screened::PROGRAM,
        &screened::VERTEX_MAIN,
        &screened::FRAGMENT_MAIN,
    )?)
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::covered;

    const fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    #[test]
    fn footage_is_shown_whole_and_bars_fill_what_its_shape_leaves() {
        assert_eq!(covered(size(1920, 1080), size(1920, 1080)), [1.0, 1.0]);
        assert_eq!(covered(size(2000, 1000), size(1000, 1000)), [1.0, 0.5]);
        assert_eq!(covered(size(1000, 1000), size(2000, 1000)), [0.5, 1.0]);
    }
}
