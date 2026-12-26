use std::iter;

const AS_GOOD_AS_THERE: f64 = 1e-6;
const ON_THE_TURN: f64 = 1e-4;
const SHORTEST_LOOP: f64 = 0.1;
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
struct Turns {
    from: f64,
    to: f64,
    slack: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    spans: [Span; MOST_METER_CHANGES + 1],
    spans_are: usize,
    turns: Option<Turns>,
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
            turns: None,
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
        meter.turns = self.turns;
        meter
    }

    pub fn range_within(from: f64, to: f64, lasts: f64) -> Option<(f64, f64)> {
        let to = if to == 0.0 { lasts } else { to };

        let makes_sense = from.is_finite()
            && to.is_finite()
            && from >= 0.0
            && to <= lasts
            && to - from >= SHORTEST_LOOP - AS_GOOD_AS_THERE;

        makes_sense.then_some((from, to))
    }

    #[must_use]
    pub fn with_loop(self, from: f64, to: f64, lasts: f64) -> Self {
        let turns = Self::range_within(from, to, lasts)
            .map(|(from, to)| {
                if from == 0.0 && to == lasts {
                    Turns::of_all(lasts)
                } else {
                    Turns {
                        from,
                        to,
                        slack: ON_THE_TURN,
                    }
                }
            })
            .or_else(|| (lasts.is_finite() && lasts > 0.0).then(|| Turns::of_all(lasts)));

        Self { turns, ..self }
    }

    pub fn range(self) -> Option<(f64, f64)> {
        self.turns.map(|turns| (turns.from, turns.to))
    }

    pub fn source_at(self, elapsed: f64) -> f64 {
        let elapsed = elapsed.max(0.0);

        match self.turns {
            Some(Turns { from, to, .. }) if elapsed >= to => {
                from + (elapsed - to).rem_euclid(to - from)
            }

            _ => elapsed,
        }
    }

    pub fn off_by(self, told: f64, gone: f64) -> f64 {
        let Some(Turns { from, to, slack }) = self.turns else {
            return told - gone;
        };

        let (told, gone) = (self.source_at(told), self.source_at(gone));

        let off_by = told - gone;

        if told.min(gone) < from - slack {
            return off_by;
        }

        off_by - (off_by / (to - from)).round() * (to - from)
    }

    pub fn beat_at(self, seconds: f64) -> Beat {
        self.beat_in_piece(self.source_at(seconds))
    }

    pub fn beat_after(self, after: f64, lasts: f64) -> Option<(f64, Beat)> {
        let turns = self.turns.unwrap_or_else(|| Turns::of_all(lasts));
        let length = turns.to - turns.from;

        let pass = if after < turns.to {
            0.0
        } else {
            ((after - turns.from) / length).floor()
        };

        [pass, pass + 1.0].into_iter().find_map(|pass| {
            let gone = pass * length;
            let lowest = if pass > 0.0 {
                turns.from - turns.slack
            } else {
                0.0
            };

            let first = self.boundary_from(When::OnTheBeat, (after - gone).max(lowest));
            let at = iter::successors(Some(first), |at| {
                Some(self.boundary_from(When::OnTheBeat, at + ON_THE_TURN))
            })
            .find(|at| gone + at > after)?;

            (at < turns.to - turns.slack).then(|| (gone + at, self.beat_in_piece(at)))
        })
    }

    pub fn next(self, when: When, elapsed: f64, lasts: f64) -> f64 {
        let elapsed = elapsed.max(0.0);

        let Some(Turns { from, to, slack }) = self.turns else {
            return match when {
                When::AtOnce => elapsed,
                When::AtTheEnd => lasts,
                When::OnTheBeat | When::OnTheBar => self.boundary_from(when, elapsed).min(lasts),
            };
        };

        let source = self.source_at(elapsed);
        let turn = elapsed + to - source;

        match when {
            When::AtOnce => elapsed,
            When::AtTheEnd => turn,

            When::OnTheBeat | When::OnTheBar => {
                let here = self.boundary_from(when, source);

                if here < to - slack {
                    return elapsed + here - source;
                }

                let there = self.boundary_from(when, from - slack);

                if there < to - slack {
                    turn + (there - from).max(0.0)
                } else {
                    turn
                }
            }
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

    fn beat_in_piece(self, seconds: f64) -> Beat {
        let span = self.span_at(seconds);
        let seconds = (seconds - span.seconds).max(0.0);
        let each = SECONDS_A_MINUTE / span.tempo;

        let begun = (seconds / each + AS_GOOD_AS_THERE).floor().max(0.0) as u64;

        Beat {
            bar: span.bar + begun / span.beats,
            beat: begun % span.beats + 1,
            into: (seconds / each - begun as f64).clamp(0.0, 1.0),
        }
    }

    fn boundary_from(self, when: When, seconds: f64) -> f64 {
        let span = self.span_at(seconds);
        let beat = SECONDS_A_MINUTE / span.tempo;

        let each = if when == When::OnTheBar {
            beat * span.beats as f64
        } else {
            beat
        };

        let begun = ((seconds - span.seconds) / each - AS_GOOD_AS_THERE)
            .ceil()
            .max(0.0);

        (begun * each + span.seconds).min(self.next_span(seconds))
    }

    fn next_span(self, seconds: f64) -> f64 {
        self.spans[..self.spans_are]
            .iter()
            .find(|span| span.seconds > seconds + AS_GOOD_AS_THERE)
            .map_or(f64::INFINITY, |span| span.seconds)
    }
}

impl Turns {
    const fn of_all(lasts: f64) -> Self {
        Self {
            from: 0.0,
            to: lasts,
            slack: AS_GOOD_AS_THERE,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::iter;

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

            let (next, _) = meter.beat_after(0.0, LASTS).expect("a beat");

            assert!(next > 0.0 && next.is_finite());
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
    fn a_meter_that_goes_round_nowhere_ends_with_the_piece() {
        let meter = Meter::of(120.0, 4);

        assert!((meter.next(When::AtTheEnd, 1.0, 4.0) - 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_range_with_no_sense_in_it_is_the_whole_piece() {
        for (from, to) in [
            (3.0, 1.0),
            (1.0, 1.05),
            (0.0, 9.5),
            (9.0, 0.0),
            (-1.0, 2.0),
            (f64::NAN, 2.0),
            (1.0, f64::INFINITY),
        ] {
            let meter = Meter::of(120.0, 4).with_loop(from, to, LASTS);

            assert_eq!(Meter::range_within(from, to, LASTS), None, "{from} {to}");
            assert_eq!(meter.range(), Some((0.0, LASTS)), "{from} {to}");
        }

        for (from, to) in [(0.0, 0.0), (0.2, 0.3), (2.0, 0.0), (0.0, LASTS)] {
            assert!(
                Meter::range_within(from, to, LASTS).is_some(),
                "{from} {to}"
            );
        }
    }

    #[test]
    fn the_bar_of_a_moment_is_that_of_its_place_in_the_piece_however_often_it_has_turned() {
        let meter = Meter::of(120.0, 4).with_loop(2.0, 6.0, 8.0);

        assert_eq!(meter.beat_at(5.5).bar, 3);
        assert_eq!(meter.beat_at(6.0).bar, 2);
        assert_eq!(meter.beat_at(10.0).bar, 2);
        assert_eq!(meter.beat_at(12.0).bar, 3);
        assert!((meter.next(When::AtTheEnd, 3.0, 8.0) - 6.0).abs() < 1e-9);
        assert!((meter.next(When::AtTheEnd, 7.0, 8.0) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn every_beat_of_a_range_is_found_once_and_the_turn_is_none_unless_a_beat_begins_there() {
        let meter = Meter::of(120.0, 4).with_loop(0.7, 2.2, 4.0);

        let beats: Vec<(f64, u64)> = iter::successors(meter.beat_after(-1.0, 4.0), |(at, _)| {
            meter.beat_after(*at, 4.0)
        })
        .take(11)
        .map(|(at, beat)| (at, beat.beat))
        .collect();

        let wanted = [
            (0.0, 1),
            (0.5, 2),
            (1.0, 3),
            (1.5, 4),
            (2.0, 1),
            (2.5, 3),
            (3.0, 4),
            (3.5, 1),
            (4.0, 3),
            (4.5, 4),
            (5.0, 1),
        ];

        for ((at, beat), (wanted_at, wanted_beat)) in beats.into_iter().zip(wanted) {
            assert!((at - wanted_at).abs() < 1e-9, "{at} for {wanted_at}");
            assert_eq!(beat, wanted_beat, "at {at}");
        }
    }

    #[test]
    fn two_places_a_turn_apart_are_one_place_and_the_beginning_is_its_own() {
        let meter = Meter::of(120.0, 4).with_loop(2.0, 6.0, 8.0);

        assert!(meter.off_by(11.0, 3.0).abs() < 1e-9);
        assert!((meter.off_by(6.1, 5.9) - 0.2).abs() < 1e-9);
        assert!((meter.off_by(5.9, 6.1) + 0.2).abs() < 1e-9);
        assert!((meter.off_by(1.0, 4.5) + 3.5).abs() < 1e-9);
    }

    #[test]
    fn a_loop_boundary_is_reached_in_elapsed_time_after_the_piece_has_turned() {
        let meter = Meter::of(120.0, 4).with_loop(0.0, 4.0, 4.0);

        assert!((meter.next(When::OnTheBar, 5.0, 4.0) - 6.0).abs() < 1e-9);
        assert!((meter.next(When::AtTheEnd, 5.0, 4.0) - 8.0).abs() < 1e-9);
    }
}
