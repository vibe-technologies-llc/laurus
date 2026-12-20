use laurus_interface::Interface;
use laurus_scene::{Id, Known};

use super::Stage;

#[derive(Clone, Debug, PartialEq)]
pub struct PanelThere {
    pub id: Id,
    pub ahead: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InPixels {
    pub at: [f32; 2],
    pub size: [f32; 2],
}

impl Stage {
    fn interface_seen(&self) -> Option<&Interface> {
        (!self.screen.is_hidden && self.revealed().is_none())
            .then(|| self.game.world.resource::<Interface>())
    }

    pub fn panels_at(&self, at: [f32; 2]) -> Vec<PanelThere> {
        self.interface_seen()
            .into_iter()
            .flat_map(|interface| interface.lies_at(at))
            .filter_map(|lying| {
                Some(PanelThere {
                    id: self.game.world.get::<Id>(lying.of)?.clone(),
                    ahead: lying.ahead,
                })
            })
            .collect()
    }

    pub fn panel_of(&self, id: &Id) -> Option<InPixels> {
        let of = self.game.world.resource::<Known>().entity(id)?;
        let rect = self.interface_seen()?.is_laid_in(of)?;

        Some(InPixels {
            at: rect.at,
            size: rect.size,
        })
    }
}
