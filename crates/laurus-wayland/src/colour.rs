use laurus_color::ImageDescription;
use laurus_platform::Event;
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop, protocol::wl_surface::WlSurface,
};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_feedback_v1::{self, WpColorManagementSurfaceFeedbackV1},
    wp_color_management_surface_v1::WpColorManagementSurfaceV1,
    wp_color_manager_v1::{self, RenderIntent, WpColorManagerV1},
    wp_image_description_creator_params_v1::WpImageDescriptionCreatorParamsV1,
    wp_image_description_info_v1::{self, WpImageDescriptionInfoV1},
    wp_image_description_v1::{self, Cause, WpImageDescriptionV1},
};

use crate::{
    described::{
        Accepted, Told, Wire, dimmest_told, primaries_told, transfer_named, transfer_of_power,
    },
    error::{Error, Refused, Result},
    state::State,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Preferred { reading: u32 },
    Declared,
}

pub struct Managed {
    manager: WpColorManagerV1,
    surface: WpColorManagementSurfaceV1,
    feedback: WpColorManagementSurfaceFeedbackV1,
}

struct Reading {
    number: u32,
    description: WpImageDescriptionV1,
    told: Told,
}

pub enum Made {
    Ready(WpImageDescriptionV1),
    Refused(Refused),
}

pub struct Colour {
    pub accepted: Accepted,
    pub heard_all_that_is_accepted: bool,
    pub says_when_the_preference_changes: bool,
    pub preferred: ImageDescription,
    pub declared: ImageDescription,
    pub made: Option<Made>,
    managed: Option<Managed>,
    reading: Option<Reading>,
    readings: u32,
}

impl Default for Colour {
    fn default() -> Self {
        Self {
            accepted: Accepted::default(),
            heard_all_that_is_accepted: false,
            says_when_the_preference_changes: false,
            preferred: ImageDescription::UNDESCRIBED,
            declared: ImageDescription::UNDESCRIBED,
            made: None,
            managed: None,
            reading: None,
            readings: 0,
        }
    }
}

impl Colour {
    pub fn is_managed(&self) -> bool {
        self.managed.is_some()
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn manage(
        &mut self,
        manager: WpColorManagerV1,
        surface: &WlSurface,
        queue: &QueueHandle<State>,
    ) {
        if let Some(feature) = self.accepted.lacks() {
            tracing::warn!(
                ?feature,
                "the compositor's colour management lacks a part laurus describes its pixels with; \
                 they are taken for sRGB, without wide gamut or HDR"
            );
            manager.destroy();
            return;
        }

        self.preferred = self.accepted.nearest_to_undescribed();
        self.managed = Some(Managed {
            surface: manager.get_surface(surface, queue, ()),
            feedback: manager.get_surface_feedback(surface, queue, ()),
            manager,
        });
        self.read_what_is_preferred(queue);
    }

    fn read_what_is_preferred(&mut self, queue: &QueueHandle<State>) {
        let Some(managed) = &self.managed else {
            return;
        };

        if let Some(overtaken) = self.reading.take() {
            overtaken.description.destroy();
        }

        self.readings = self.readings.wrapping_add(1);
        self.reading = Some(Reading {
            number: self.readings,
            description: managed.feedback.get_preferred_parametric(
                queue,
                Purpose::Preferred {
                    reading: self.readings,
                },
            ),
            told: Told::default(),
        });
    }

    fn told_in(&mut self, reading: u32) -> Option<&mut Told> {
        self.reading
            .as_mut()
            .filter(|current| current.number == reading)
            .map(|current| &mut current.told)
    }

    fn finish(&mut self, reading: u32) -> Option<Told> {
        let current = self.reading.take_if(|current| current.number == reading)?;

        current.description.destroy();
        Some(current.told)
    }

    pub fn wire_for(&self, pixels: &ImageDescription) -> Result<Option<Wire>> {
        if *pixels == self.declared {
            return Ok(None);
        }

        if !self.is_managed() {
            return Err(Error::ColourUnmanaged);
        }

        Wire::of(pixels, &self.accepted)
            .map(Some)
            .map_err(|why| Error::Undeclarable { why })
    }

    pub fn make(&mut self, wire: &Wire, queue: &QueueHandle<State>) {
        let Some(managed) = &self.managed else {
            return;
        };

        let creator = managed.manager.create_parametric_creator(queue, ());
        let [
            red_x,
            red_y,
            green_x,
            green_y,
            blue_x,
            blue_y,
            white_x,
            white_y,
        ] = wire.primaries;

        creator.set_tf_named(wire.transfer);
        creator.set_primaries(
            red_x, red_y, green_x, green_y, blue_x, blue_y, white_x, white_y,
        );
        creator.set_luminances(
            wire.range.minimum_in_ten_thousandths,
            wire.range.maximum,
            wire.reference,
        );

        if let Some((primaries, range)) = wire.target {
            let [
                red_x,
                red_y,
                green_x,
                green_y,
                blue_x,
                blue_y,
                white_x,
                white_y,
            ] = primaries;

            creator.set_mastering_display_primaries(
                red_x, red_y, green_x, green_y, blue_x, blue_y, white_x, white_y,
            );
            creator.set_mastering_luminance(range.minimum_in_ten_thousandths, range.maximum);
        }

        self.made = None;
        creator.create(queue, Purpose::Declared);
    }

    pub fn declare_what_was_made(&mut self, pixels: &ImageDescription) -> Result<()> {
        match (self.made.take(), &self.managed) {
            (Some(Made::Ready(description)), Some(managed)) => {
                managed
                    .surface
                    .set_image_description(&description, RenderIntent::Perceptual);
                description.destroy();

                self.declared = *pixels;
                Ok(())
            }

            (Some(Made::Refused(cause)), _) => Err(Error::DescriptionRefused { cause }),
            (_, _) => Err(Error::ColourUnmanaged),
        }
    }
}

fn refused_for(cause: WEnum<Cause>) -> Refused {
    match cause {
        WEnum::Value(Cause::LowVersion) => Refused::VersionTooLow,
        WEnum::Value(Cause::Unsupported) => Refused::Unsupported,
        WEnum::Value(Cause::OperatingSystem) => Refused::OperatingSystem,
        WEnum::Value(Cause::NoOutput) => Refused::NoOutput,
        WEnum::Value(_) => Refused::Unnamed { cause: u32::MAX },
        WEnum::Unknown(cause) => Refused::Unnamed { cause },
    }
}

impl Dispatch<WpColorManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpColorManagerV1,
        event: wp_color_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wp_color_manager_v1::Event::SupportedFeature {
                feature: WEnum::Value(feature),
            } => state.colour.accepted.features.push(feature),
            wp_color_manager_v1::Event::SupportedTfNamed {
                tf: WEnum::Value(transfer),
            } => state.colour.accepted.transfers.push(transfer),
            wp_color_manager_v1::Event::Done => state.colour.heard_all_that_is_accepted = true,
            _ => {}
        }
    }
}

impl Dispatch<WpColorManagementSurfaceFeedbackV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpColorManagementSurfaceFeedbackV1,
        event: wp_color_management_surface_feedback_v1::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let wp_color_management_surface_feedback_v1::Event::PreferredChanged { .. }
        | wp_color_management_surface_feedback_v1::Event::PreferredChanged2 { .. } = event
        {
            state.colour.read_what_is_preferred(queue);
        }
    }
}

impl Dispatch<WpImageDescriptionV1, Purpose> for State {
    fn event(
        state: &mut Self,
        description: &WpImageDescriptionV1,
        event: wp_image_description_v1::Event,
        purpose: &Purpose,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match (event, *purpose) {
            (
                wp_image_description_v1::Event::Ready { .. }
                | wp_image_description_v1::Event::Ready2 { .. },
                Purpose::Preferred { reading },
            ) => {
                if state.colour.told_in(reading).is_some() {
                    description.get_information(queue, reading);
                }
            }

            (
                wp_image_description_v1::Event::Ready { .. }
                | wp_image_description_v1::Event::Ready2 { .. },
                Purpose::Declared,
            ) => state.colour.made = Some(Made::Ready(description.clone())),

            (
                wp_image_description_v1::Event::Failed { cause, msg },
                Purpose::Preferred { reading },
            ) => {
                tracing::warn!(
                    ?cause,
                    said = msg,
                    "the compositor could not say which image description it prefers"
                );
                state.colour.finish(reading);
            }

            (wp_image_description_v1::Event::Failed { cause, msg }, Purpose::Declared) => {
                tracing::warn!(
                    ?cause,
                    said = msg,
                    "the compositor refused an image description"
                );
                description.destroy();
                state.colour.made = Some(Made::Refused(refused_for(cause)));
            }

            _ => {}
        }
    }
}

impl Dispatch<WpImageDescriptionInfoV1, u32> for State {
    fn event(
        state: &mut Self,
        _: &WpImageDescriptionInfoV1,
        event: wp_image_description_info_v1::Event,
        reading: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_image_description_info_v1::Event::Done = event {
            state.prefer(*reading);
            return;
        }

        let Some(told) = state.colour.told_in(*reading) else {
            return;
        };

        match event {
            wp_image_description_info_v1::Event::Primaries {
                r_x,
                r_y,
                g_x,
                g_y,
                b_x,
                b_y,
                w_x,
                w_y,
            } => told.primaries = Some(primaries_told([r_x, r_y, g_x, g_y, b_x, b_y, w_x, w_y])),

            wp_image_description_info_v1::Event::TfNamed {
                tf: WEnum::Value(name),
            } => told.transfer = transfer_named(name),

            wp_image_description_info_v1::Event::TfPower { eexp } => {
                told.transfer = transfer_of_power(eexp);
            }

            wp_image_description_info_v1::Event::Luminances {
                min_lum,
                max_lum,
                reference_lum,
            } => {
                told.luminances = Some(laurus_color::Luminances {
                    minimum: dimmest_told(min_lum),
                    maximum: f64::from(max_lum),
                    reference: f64::from(reference_lum),
                });
            }

            wp_image_description_info_v1::Event::TargetPrimaries {
                r_x,
                r_y,
                g_x,
                g_y,
                b_x,
                b_y,
                w_x,
                w_y,
            } => {
                told.target_primaries =
                    Some(primaries_told([r_x, r_y, g_x, g_y, b_x, b_y, w_x, w_y]));
            }

            wp_image_description_info_v1::Event::TargetLuminance { min_lum, max_lum } => {
                told.target_range = Some((dimmest_told(min_lum), f64::from(max_lum)));
            }

            _ => {}
        }
    }
}

impl State {
    fn prefer(&mut self, reading: u32) {
        let Some(told) = self.colour.finish(reading) else {
            return;
        };
        let Some(preferred) = told.description(&self.colour.accepted) else {
            tracing::warn!(
                ?told,
                "the image description the compositor prefers cannot be followed"
            );
            return;
        };

        if preferred == self.colour.preferred {
            return;
        }

        self.colour.preferred = preferred;

        if self.colour.says_when_the_preference_changes {
            self.events.push(Event::PreferredDescriptionChanged);
        }
    }
}

delegate_noop!(State: WpColorManagementSurfaceV1);
delegate_noop!(State: WpImageDescriptionCreatorParamsV1);

#[cfg(test)]
mod tests {
    use laurus_color::{ImageDescription, Primaries};

    use super::Colour;
    use crate::error::Error;

    #[test]
    fn a_window_whose_colour_nobody_manages_is_taken_for_what_is_undescribed() {
        let colour = Colour::default();

        assert!(!colour.is_managed());
        assert!(!colour.is_reading());
        assert_eq!(colour.preferred, ImageDescription::UNDESCRIBED);
        assert_eq!(colour.declared, ImageDescription::UNDESCRIBED);
    }

    #[test]
    fn where_nobody_manages_colour_only_what_is_assumed_can_be_declared() {
        let colour = Colour::default();
        let wider = ImageDescription {
            primaries: Primaries::BT2020,
            ..ImageDescription::UNDESCRIBED
        };

        assert!(matches!(
            colour.wire_for(&ImageDescription::UNDESCRIBED),
            Ok(None)
        ));
        assert!(matches!(
            colour.wire_for(&wider),
            Err(Error::ColourUnmanaged)
        ));
    }
}
