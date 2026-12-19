use std::{num::NonZeroU32, time::Duration};

use laurus_platform::Event;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::presentation_time::client::{
    wp_presentation::{self, WpPresentation},
    wp_presentation_feedback::{self, WpPresentationFeedback},
};

use crate::state::State;

impl Dispatch<WpPresentation, ()> for State {
    fn event(
        _: &mut Self,
        _: &WpPresentation,
        _: wp_presentation::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpPresentationFeedback, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wp_presentation_feedback::Event::Presented {
            tv_sec_hi,
            tv_sec_lo,
            tv_nsec,
            refresh,
            ..
        } = event
        else {
            return;
        };

        let seconds = (u64::from(tv_sec_hi) << u32::BITS) | u64::from(tv_sec_lo);

        state.events.push(Event::Seen {
            at: Duration::from_secs(seconds).saturating_add(Duration::from_nanos(tv_nsec.into())),
            refresh: NonZeroU32::new(refresh)
                .map(|nanoseconds| Duration::from_nanos(nanoseconds.get().into())),
        });
    }
}
