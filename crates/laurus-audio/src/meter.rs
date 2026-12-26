const AS_GOOD_AS_THERE: f64 = 1e-6;
const SECONDS_A_MINUTE: f64 = 60.0;

pub const MOST_METER_CHANGES: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeterChange {
    pub bar: u64,
    pub tempo: f64,
    pub beats: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    bar: u64,
    beat: u64,
    seconds: f64,
    tempo: f64,
    beats: u64,
}

const FIRST_SPAN: Span = Span {
    bar: 1,
    beat: 0,
    seconds: 0.0,
    tempo: 120.0,
    beats: 4,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    spans: [Span; MOST_METER_CHANGES + 1],
    spans_are: usize,
    loops_from: f64,
    loops_to: f64,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum When {
    AtOnce,
    OnTheBeat,
    #[default]
    OnTheBar,
    AtTheEnd,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub bar: u64,
    pub beat: u64,
    pub into: f64,
}

impl Meter {
    pub fn of(beats_a_minute: f64, beats_a_bar: u32) -> Self {
        let tempo = if beats_a_minute.is_finite() {
            beats_a_minute.clamp(1.0, 1000.0)
        } else {
            120.0
        };
        let beats = u64::from(beats_a_bar.max(1));

        Self {
            spans: [Span {
                tempo,
                beats,
                ..FIRST_SPAN
            }; MOST_METER_CHANGES + 1],
            spans_are: 1,
            loops_from: 0.0,
            loops_to: 0.0,
        }
    }

    pub fn with_changes(self, changes: &[MeterChange]) -> Self {
        let first = self.spans[0];
        let mut ordered = [MeterChange::default(); MOST_METER_CHANGES];
        let mut changes_are = 0;

        for change in changes.iter().copied().take(MOST_METER_CHANGES) {
            let change = MeterChange {
                bar: change.bar.max(1),
                tempo: if change.tempo.is_finite() {
                    change.tempo.clamp(1.0, 1000.0)
                } else {
                    first.tempo
                },
                beats: change.beats.max(1),
            };
            let at = ordered[..changes_are]
                .iter()
                .position(|other| other.bar > change.bar)
                .unwrap_or(changes_are);

            if changes_are < MOST_METER_CHANGES {
                ordered.copy_within(at..changes_are, at + 1);
                ordered[at] = change;
                changes_are += 1;
            }
        }

        let mut meter = Self::of(first.tempo, first.beats as u32);
        let mut spans = [Span {
            tempo: first.tempo,
            beats: first.beats,
            ..FIRST_SPAN
        }; MOST_METER_CHANGES + 1];
        let mut spans_are = 1;
        let mut current_bar = 1;
        let mut current_beat = 0;
        let mut seconds = 0.0;
        let mut tempo = first.tempo;
        let mut beats = first.beats;

        for change in ordered[..changes_are].iter().copied() {
            if change.bar > current_bar {
                let bars = change.bar - current_bar;

                seconds += bars as f64 * beats as f64 * SECONDS_A_MINUTE / tempo;
                current_beat += bars * beats;
                current_bar = change.bar;
            }

            tempo = change.tempo;
            beats = u64::from(change.beats);
            spans[spans_are] = Span {
                bar: current_bar,
                beat: current_beat,
                seconds,
                tempo,
                beats,
            };
            spans_are += 1;
        }

        meter.spans = spans;
        meter.spans_are = spans_are;
        meter.loops_from = self.loops_from;
        meter.loops_to = self.loops_to;
        meter
    }

    pub fn with_loop(self, from: f64, to: f64, lasts: f64) -> Self {
        let from = if from.is_finite() && from > 0.0 {
            from
        } else {
            0.0
        };
        let to = if to.is_finite() && to > 0.0 {
            to
        } else {
            lasts
        };

        if !lasts.is_finite() || lasts <= 0.0 || from >= to || to > lasts || to - from < 0.1 {
            return Self {
                loops_from: 0.0,
                loops_to: lasts.max(0.0),
                ..self
            };
        }

        Self {
            loops_from: from,
            loops_to: to,
            ..self
        }
    }

    pub fn seconds_a_beat(self) -> f64 {
        SECONDS_A_MINUTE / self.spans[0].tempo
    }

    pub const fn loop_from(self) -> f64 {
        self.loops_from
    }

    pub const fn loop_to(self) -> f64 {
        self.loops_to
    }

    pub const fn has_changes(self) -> bool {
        self.spans_are > 1
    }

    pub fn beats_begun_by(self, seconds: f64) -> u64 {
        let (source, cycles) = self.source_and_cycles(seconds);
        let begun = self.begun_at_source(source);
        begun + cycles.saturating_mul(self.beats_in_loop())
    }

    pub fn source_at(self, seconds: f64) -> f64 {
        self.source_and_cycles(seconds.max(0.0)).0
    }

    pub fn beat(self, begun: u64) -> Beat {
        Beat {
            bar: begun / self.spans[0].beats + 1,
            beat: begun % self.spans[0].beats + 1,
            into: 0.0,
        }
    }

    pub fn beat_at(self, seconds: f64) -> Beat {
        let (source, cycles) = self.source_and_cycles(seconds.max(0.0));
        let (mut beat, into) = self.beat_at_source(source);

        beat.bar += cycles.saturating_mul(self.bars_in_loop());

        Beat { into, ..beat }
    }

    pub fn next(self, when: When, seconds: f64, lasts: f64) -> f64 {
        let (source, _) = self.source_and_cycles(seconds.max(0.0));
        let end = if self.loops_to > 0.0 {
            self.loops_to.min(lasts)
        } else {
            lasts
        };

        match when {
            When::AtOnce => source,
            When::AtTheEnd => end,
            When::OnTheBeat => self.next_beat(source).min(end),
            When::OnTheBar => self.next_bar(source).min(end),
        }
    }

    pub fn next_elapsed(self, when: When, elapsed: f64, lasts: f64) -> f64 {
        if when == When::AtTheEnd {
            return self.next_end(elapsed, lasts);
        }

        let source = self.source_at(elapsed);
        let next = self.next(when, source, lasts);

        if self.loops_to <= self.loops_from {
            next
        } else if elapsed >= self.loops_to {
            elapsed + (next - source).max(0.0)
        } else if next >= self.loops_to {
            elapsed + self.loops_to - source
        } else {
            next
        }
    }

    fn next_end(self, elapsed: f64, lasts: f64) -> f64 {
        if self.loops_to <= self.loops_from {
            return lasts;
        }

        if elapsed < self.loops_to {
            self.loops_to.min(lasts)
        } else {
            elapsed + self.loops_to - self.source_at(elapsed)
        }
    }

    fn span_at(self, seconds: f64) -> Span {
        self.spans[..self.spans_are]
            .iter()
            .rev()
            .find(|span| span.seconds <= seconds + AS_GOOD_AS_THERE)
            .copied()
            .unwrap_or(self.spans[0])
    }

    fn beat_at_source(self, seconds: f64) -> (Beat, f64) {
        let span = self.span_at(seconds);
        let seconds = (seconds - span.seconds).max(0.0);
        let each = SECONDS_A_MINUTE / span.tempo;

        let begun = (seconds / each + AS_GOOD_AS_THERE).floor().max(0.0) as u64;

        (
            Beat {
                bar: span.bar + begun / span.beats,
                beat: begun % span.beats + 1,
                into: 0.0,
            },
            (seconds / each - begun as f64).clamp(0.0, 1.0),
        )
    }

    fn begun_at_source(self, seconds: f64) -> u64 {
        let span = self.span_at(seconds);
        let each = SECONDS_A_MINUTE / span.tempo;

        span.beat + ((seconds - span.seconds).max(0.0) / each + AS_GOOD_AS_THERE).floor() as u64
    }

    fn source_and_cycles(self, seconds: f64) -> (f64, u64) {
        let length = self.loops_to - self.loops_from;

        if length <= 0.0 || seconds < self.loops_to {
            return (seconds, 0);
        }

        let after = seconds - self.loops_to;
        let cycles = after.div_euclid(length).floor() as u64 + 1;

        (self.loops_from + after.rem_euclid(length), cycles)
    }

    fn beats_in_loop(self) -> u64 {
        if self.loops_to <= self.loops_from {
            return 0;
        }

        let first = self.next_beat(self.loops_from);
        let last = self.begun_at_source((self.loops_to - AS_GOOD_AS_THERE).max(self.loops_from));
        let first = self.begun_at_source(first);

        last.saturating_sub(first) + u64::from(first <= last)
    }

    fn bars_in_loop(self) -> u64 {
        if self.loops_to <= self.loops_from {
            return 0;
        }

        let first = self.next_bar(self.loops_from);
        let from = self.beat_at_source(first).0.bar;
        let to = self
            .beat_at_source((self.loops_to - AS_GOOD_AS_THERE).max(self.loops_from))
            .0
            .bar;

        to.saturating_sub(from) + u64::from(first <= self.loops_to - AS_GOOD_AS_THERE)
    }

    fn next_beat(self, seconds: f64) -> f64 {
        let span = self.span_at(seconds);
        let each = SECONDS_A_MINUTE / span.tempo;

        let next = ((seconds - span.seconds) / each - AS_GOOD_AS_THERE)
            .ceil()
            .max(0.0)
            * each
            + span.seconds;

        next.min(self.next_span(seconds)).max(seconds)
    }

    fn next_bar(self, seconds: f64) -> f64 {
        let span = self.span_at(seconds);
        let each = SECONDS_A_MINUTE / span.tempo;

        let bar = ((seconds - span.seconds).max(0.0) / each / span.beats as f64 - AS_GOOD_AS_THERE)
            .ceil()
            .max(0.0);

        (span.seconds + bar * each * span.beats as f64).min(self.next_span(seconds))
    }

    fn next_span(self, seconds: f64) -> f64 {
        self.spans[..self.spans_are]
            .iter()
            .find(|span| span.seconds > seconds + AS_GOOD_AS_THERE)
            .map_or(f64::INFINITY, |span| span.seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::{Beat, Meter, MeterChange, When};

    const LASTS: f64 = 9.0;

    #[test]
    fn a_beat_is_counted_from_one_within_a_bar_and_says_how_far_into_it_one_is() {
        let meter = Meter::of(120.0, 4);

        let first = meter.beat_at(0.0);
        let sixth = meter.beat_at(2.75);

        assert_eq!((first.bar, first.beat), (1, 1));
        assert_eq!((sixth.bar, sixth.beat), (2, 2));
        assert!((sixth.into - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_next_beat_bar_or_end_is_never_behind_and_the_one_there_counts() {
        let meter = Meter::of(120.0, 4);
        let next = |when, seconds| meter.next(when, seconds, LASTS);

        assert!((next(When::AtOnce, 1.3) - 1.3).abs() < 1e-9);
        assert!((next(When::OnTheBeat, 1.3) - 1.5).abs() < 1e-9);
        assert!((next(When::OnTheBar, 1.3) - 2.0).abs() < 1e-9);
        assert!((next(When::OnTheBar, 2.0) - 2.0).abs() < 1e-9);
        assert!((next(When::OnTheBar, 8.1) - LASTS).abs() < 1e-9);
        assert!((next(When::AtTheEnd, 1.3) - LASTS).abs() < 1e-9);
    }

    #[test]
    fn a_tempo_that_makes_no_sense_still_counts() {
        for tempo in [0.0, -3.0, f64::NAN, f64::INFINITY] {
            let meter = Meter::of(tempo, 0);

            assert!(meter.seconds_a_beat().is_finite());
            assert_eq!(meter.beat_at(0.0).beat, 1);
        }
    }

    #[test]
    fn a_change_starts_at_its_bar_and_keeps_the_following_beats_in_step() {
        let meter = Meter::of(120.0, 4).with_changes(&[MeterChange {
            bar: 2,
            tempo: 60.0,
            beats: 3,
        }]);

        assert_eq!(
            meter.beat_at(1.99),
            Beat {
                bar: 1,
                beat: 4,
                into: 0.98
            }
        );
        assert_eq!(meter.beat_at(2.0).beat, 1);
        assert_eq!(meter.beat_at(5.0).bar, 3);
        assert!((meter.next(When::OnTheBar, 1.0, 20.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_change_starts_its_next_beat_and_bar_from_their_span() {
        let meter = Meter::of(120.0, 4).with_changes(&[MeterChange {
            bar: 2,
            tempo: 100.0,
            beats: 4,
        }]);

        assert!((meter.next(When::OnTheBeat, 2.1, LASTS) - 2.6).abs() < 1e-9);
        assert!((meter.next(When::OnTheBar, 2.1, LASTS) - 4.4).abs() < 1e-9);
        assert!((meter.next(When::OnTheBeat, 1.9, LASTS) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_non_looping_meter_ends_at_the_piece_even_when_loop_bounds_were_requested() {
        let meter = Meter::of(120.0, 4);

        assert!((meter.next(When::AtTheEnd, 1.0, 4.0) - 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_loop_counts_only_beat_and_bar_starts_inside_its_bounds() {
        let meter = Meter::of(120.0, 4).with_loop(0.25, 1.25, 4.0);

        assert_eq!(meter.beats_begun_by(1.25), 2);
        assert_eq!(meter.beat_at(1.25).bar, 1);
        assert_eq!(meter.beat_at(2.5).bar, 1);
    }

    #[test]
    fn a_loop_boundary_is_reached_in_elapsed_time_after_the_piece_has_turned() {
        let meter = Meter::of(120.0, 4).with_loop(0.0, 4.0, 4.0);

        assert!((meter.next_elapsed(When::OnTheBar, 5.0, 4.0) - 6.0).abs() < 1e-9);
        assert!((meter.next_elapsed(When::AtTheEnd, 5.0, 4.0) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_loop_counts_bars_on_each_turn_and_uses_the_loop_start_again() {
        let meter = Meter::of(120.0, 4).with_loop(2.0, 6.0, 8.0);

        assert_eq!(meter.beat_at(6.0).bar, 4);
        assert_eq!(meter.beat_at(10.0).bar, 6);
        assert_eq!(meter.beat_at(6.0).beat, 1);
        assert!((meter.next(When::AtTheEnd, 3.0, 8.0) - 6.0).abs() < 1e-9);
    }
}
