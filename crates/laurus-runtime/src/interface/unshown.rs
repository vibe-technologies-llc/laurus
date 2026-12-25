use bevy_ecs::world::{Mut, World};
use laurus_interface::Interface;

use super::{font_of, pictures::Held};
use crate::roots::Roots;

pub(crate) fn is_measured_without_a_screen(world: &mut World, roots: &Roots) {
    if !world.contains_resource::<Interface>() {
        return;
    }

    world.resource_scope(|_, mut interface: Mut<'_, Interface>| {
        for lacking in interface.pictures_lacking() {
            match roots.found(&lacking.file).and_then(Held::read) {
                Ok(picture) => {
                    let size = picture.size();

                    interface.give_picture(&lacking.file, [size.width, size.height]);
                }

                Err(error) => tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "a picture is left out"
                ),
            }
        }

        for file in interface.fonts_lacking() {
            let given = font_of(roots, &file);
            let is_a_font = match given {
                Ok(bytes) => interface.give_font(&file, bytes),

                Err(error) => {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "words are measured in the font of the engine"
                    );

                    false
                }
            };

            if !is_a_font {
                interface.give_font(&file, Vec::new());
            }
        }
    });
}
