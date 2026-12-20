use std::{
    num::NonZeroU32,
    time::{Duration, Instant},
};

use laurus_platform::{Event, Picture};
use rustix::time::{ClockId, Timespec, clock_gettime};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::presentation_time::client::{
    wp_presentation::{self, WpPresentation},
    wp_presentation_feedback::{self, WpPresentationFeedback},
};

use crate::state::State;

const CLOCKS_A_COMPOSITOR_MAY_NAME: [ClockId; 4] = [
    ClockId::Monotonic,
    ClockId::MonotonicRaw,
    ClockId::Boottime,
    ClockId::Realtime,
];

fn clock_of(number: u32) -> Option<ClockId> {
    CLOCKS_A_COMPOSITOR_MAY_NAME
        .into_iter()
        .find(|clock| u32::try_from(*clock as i32) == Ok(number))
}

fn said(time: Timespec) -> Duration {
    let seconds = u64::try_from(time.tv_sec).unwrap_or_default();
    let nanoseconds = u64::try_from(time.tv_nsec).unwrap_or_default();

    Duration::from_secs(seconds).saturating_add(Duration::from_nanos(nanoseconds))
}

fn moved(instant: Instant, from: Duration, to: Duration) -> Instant {
    let moved = if to < from {
        instant.checked_sub(from - to)
    } else {
        instant.checked_add(to - from)
    };

    moved.unwrap_or(instant)
}

impl Dispatch<WpPresentation, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpPresentation,
        event: wp_presentation::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_presentation::Event::ClockId { clk_id } = event {
            state.seen_by = clock_of(clk_id);

            if state.seen_by.is_none() {
                tracing::warn!(
                    clock = clk_id,
                    "the compositor tells time by a clock not known here; a picture counts as seen when that is heard"
                );
            }
        }
    }
}

impl Dispatch<WpPresentationFeedback, Picture> for State {
    fn event(
        state: &mut Self,
        _: &WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        picture: &Picture,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let picture = *picture;

        match event {
            wp_presentation_feedback::Event::Presented {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
                refresh,
                ..
            } => {
                let seconds = (u64::from(tv_sec_hi) << u32::BITS) | u64::from(tv_sec_lo);
                let at = Duration::from_secs(seconds)
                    .saturating_add(Duration::from_nanos(tv_nsec.into()));

                let now = Instant::now();

                state.events.push(Event::Seen {
                    picture,
                    at: state
                        .seen_by
                        .map_or(now, |clock| moved(now, said(clock_gettime(clock)), at)),
                    refresh: NonZeroU32::new(refresh)
                        .map(|nanoseconds| Duration::from_nanos(nanoseconds.get().into())),
                });
            }

            wp_presentation_feedback::Event::Discarded => {
                state.events.push(Event::NeverSeen { picture });
            }

            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use rustix::time::ClockId;

    use super::{clock_of, moved};

    #[test]
    fn a_time_of_another_clock_is_as_far_from_now_as_it_is_there() {
        let now = Instant::now();
        let [earlier, later] = [40, 43].map(Duration::from_millis);
        let apart = Duration::from_millis(3);

        assert_eq!(moved(now, later, earlier), now - apart);
        assert_eq!(moved(now, earlier, later), now + apart);
        assert_eq!(moved(now, earlier, Duration::MAX), now);
    }

    #[test]
    fn a_clock_is_known_by_its_number_and_one_made_up_is_not() {
        assert!(matches!(clock_of(0), Some(ClockId::Realtime)));
        assert!(matches!(clock_of(1), Some(ClockId::Monotonic)));
        assert!(clock_of(u32::MAX).is_none());
    }
}
