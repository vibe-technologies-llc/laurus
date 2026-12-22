use egui::{Rect, Response, Role, Ui, accesskit::Orientation, pos2, vec2};
use laurus_scene::{Id, Keys};

use super::{
    LEAST_SECONDS_ACROSS, Timeline,
    lanes::{Under, bar_in, placed, told_of},
    told, whole,
};
use crate::{
    along::{Scale, held_within, zoomed},
    aloud::{self, End, Pressed, Shown, Steps, Thing},
    bench::Bench,
    timing::{self, Edge, KeyOfALane, Row, Track, begins_of, chosen_on_it, exact},
};

const A_STEP: f64 = 0.1;
const A_LONG_STEP: f64 = 1.0;
const ZOOMED_A_PRESS: f64 = 1.25;
const HALF_A_SPOT: f32 = 7.0;

pub struct Spot<'a> {
    row: usize,
    at: f64,
    rect: Rect,
    is: Under<'a>,
}

impl Spot<'_> {
    fn is_chosen(&self, bench: &Bench) -> bool {
        match &self.is {
            Under::Bar(bar, _) => bench.chosen.contains(&bar.id),

            Under::Key(lane, keys, key) => bench
                .key
                .as_ref()
                .is_some_and(|chosen| chosen.lane == **lane && chosen.within(keys) == Some(*key)),

            Under::Row(row) => {
                bench.key.is_none()
                    && matches!(&row.track, Track::Lane(lane) if bench.foremost.as_ref() == Some(lane))
            }

            Under::Nothing => false,
        }
    }

    fn is_stood_on(&self, bench: &Bench) -> bool {
        match &self.is {
            Under::Bar(bar, _) => bench.foremost.as_ref() == Some(&bar.id),
            _ => self.is_chosen(bench),
        }
    }

    fn named(&self, timeline: &timing::Timeline) -> String {
        let row = &timeline.rows[self.row];
        let said = told_of(&self.is).map(|said| said.replace('\n', " "));

        match (&self.is, said) {
            (Under::Row(_), Some(said)) => format!("{}, {said}", row.named),
            (Under::Row(_), None) => format!("{}, empty", row.named),
            (_, said) => format!("{}: {}", row.named, said.unwrap_or_default()),
        }
    }

    fn is_chosen_now(&self, bench: &mut Bench, adds: bool) {
        match &self.is {
            Under::Bar(bar, _) if !adds || !bench.chosen.contains(&bar.id) => {
                bench.choose(&bar.id, adds);
            }

            Under::Key(lane, keys, key) => {
                if let Some(key) = keys.get(*key) {
                    bench.chooses_a_key(KeyOfALane::new(lane, key.at));
                }
            }

            Under::Row(Row {
                track: Track::Lane(lane),
                ..
            }) => bench.choose(lane, false),

            Under::Bar(..) | Under::Row(_) | Under::Nothing => {}
        }
    }
}

fn is_gone_to(row: &Row) -> bool {
    matches!(row.track, Track::Lane(_)) || !row.bars.is_empty()
}

pub fn spots<'a>(timeline: &'a timing::Timeline, scale: Scale, drawn_in: Rect) -> Vec<Spot<'a>> {
    let mut spots = Vec::new();

    let rows = placed(timeline, drawn_in.min, drawn_in.width())
        .enumerate()
        .filter(|(_, (row, _))| is_gone_to(row));

    for (at, (row, lane)) in rows {
        let begins = spots.len();

        spots.extend(row.bars.iter().map(|bar| Spot {
            row: at,
            at: bar.from,
            rect: bar_in(bar, scale, lane),
            is: Under::Bar(bar, None),
        }));

        if let (Track::Lane(id), Ok(keys)) = (&row.track, &row.keys) {
            spots.extend(keys.iter().enumerate().map(|(key, held)| Spot {
                row: at,
                at: held.at,
                rect: Rect::from_center_size(
                    pos2(scale.at(held.at), lane.center().y),
                    vec2(HALF_A_SPOT * 2.0, lane.height()),
                ),
                is: Under::Key(id, keys, key),
            }));
        }

        if spots.len() == begins {
            spots.push(Spot {
                row: at,
                at: 0.0,
                rect: lane,
                is: Under::Row(row),
            });
        }

        spots[begins..].sort_by(|one, other| one.at.total_cmp(&other.at));
    }

    spots
}

fn first_of_the_chosen_lane(
    spots: &[Spot<'_>],
    timeline: &timing::Timeline,
    bench: &Bench,
) -> usize {
    spots
        .iter()
        .position(|spot| {
            matches!(
                &timeline.rows[spot.row].track,
                Track::Lane(lane) if bench.foremost.as_ref() == Some(lane)
            )
        })
        .unwrap_or_default()
}

fn beside(spots: &[Spot<'_>], now: usize, steps: Steps) -> Option<usize> {
    let stood = &spots[now];

    if steps.right != 0 {
        return now
            .checked_add_signed(steps.right as isize)
            .filter(|to| spots.get(*to).is_some_and(|spot| spot.row == stood.row));
    }

    let rows = || spots.iter().map(|spot| spot.row);
    let row = if steps.down > 0 {
        rows().filter(|row| *row > stood.row).min()
    } else {
        rows().filter(|row| *row < stood.row).max()
    }?;

    spots
        .iter()
        .enumerate()
        .filter(|(_, spot)| spot.row == row)
        .min_by(|(_, one), (_, other)| {
            (one.at - stood.at)
                .abs()
                .total_cmp(&(other.at - stood.at).abs())
        })
        .map(|(at, _)| at)
}

fn edge_of_the_row(spots: &[Spot<'_>], now: usize, end: End) -> Option<usize> {
    let is_beside = |spot: &Spot<'_>| spot.row == spots[now].row;

    match end {
        End::First => spots.iter().position(is_beside),
        End::Last => spots.iter().rposition(is_beside),
    }
}

fn moves_a_key(bench: &mut Bench, (lane, keys, key): (&Id, &Keys, usize), by: f64) -> Option<()> {
    let hand = bench.hand();
    let to = keys.get(key)?.at + by;
    let document = bench.document.as_mut()?;

    let at = timing::moves_a_key(document, lane, keys, key, to, hand)?;

    bench.key = Some(KeyOfALane::new(lane, at));

    Some(())
}

impl Timeline {
    pub(super) fn steps(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        stop: &Response,
        timeline: &timing::Timeline,
        spots: &[Spot<'_>],
    ) {
        let now = spots.iter().position(|spot| spot.is_stood_on(bench));
        let told = aloud::things(
            ui,
            stop,
            now.as_ref(),
            spots.iter().enumerate().map(|(at, spot)| Thing {
                of: at,
                shown: Shown::At(spot.rect.intersect(stop.rect)),
                is: Role::Button,
                name: spot.named(timeline),
                is_chosen: spot.is_chosen(bench),
            }),
        );

        aloud::stands_at(
            ui,
            stop,
            Some(now.map_or(stop.interact_rect, |now| spots[now].rect)),
        );

        let pressed = aloud::pressed(ui, stop);
        let steps = if pressed.adds.are_any() {
            pressed.adds
        } else {
            pressed.goes
        };

        let goes = match (now, pressed.ends_at) {
            _ if spots.is_empty() => None,
            (Some(now), Some(end)) => edge_of_the_row(spots, now, end),
            (Some(now), None) if steps.are_any() => beside(spots, now, steps),

            (Some(now), None) if pressed.pages != 0 => {
                aloud::after(spots.len(), Some(now), pressed.pages)
            }

            (None, end) if end.is_some() || steps.are_any() || pressed.pages != 0 => {
                Some(first_of_the_chosen_lane(spots, timeline, bench))
            }

            _ => None,
        };

        if let Some(to) = told.or(goes).map(|to| &spots[to]) {
            to.is_chosen_now(bench, pressed.adds.are_any());
            self.shows_the_moment(timeline, to.at);
            ui.scroll_to_rect(to.rect, None);
        }

        self.zooms_by_keys(timeline, pressed, now.map_or(self.at, |now| spots[now].at));

        let Some(stood) = now.map(|now| &spots[now]) else {
            return;
        };

        if pressed.opens {
            self.stands = true;
            self.plays = false;
            self.at = exact(stood.at.clamp(0.0, timeline.lasts));
        }

        if bench.plays {
            return;
        }

        if pressed.moves.right != 0 {
            let by = f64::from(pressed.moves.right) * A_STEP;

            self.shows_the_moment(timeline, stood.at + by);
            Self::moves_what_is_stood_on(bench, timeline, &stood.is, by);
        }

        if pressed.stretches.right != 0
            && let Under::Bar(bar, _) = stood.is
        {
            let hand = bench.hand();
            let to = bar.to + f64::from(pressed.stretches.right) * A_STEP;

            if let Some(document) = &mut bench.document {
                timing::trims(document, bar, Edge::Ends, to, hand);
            }
        }
    }

    fn moves_what_is_stood_on(
        bench: &mut Bench,
        timeline: &timing::Timeline,
        stood: &Under<'_>,
        by: f64,
    ) {
        let hand = bench.hand();

        if let Under::Key(lane, keys, key) = *stood {
            moves_a_key(bench, (lane, keys, key), by);
        } else if let Under::Bar(..) = stood
            && let Some(document) = &mut bench.document
        {
            let stood = begins_of(document, chosen_on_it(timeline, &bench.chosen));

            timing::moves(document, &stood, by, hand);
        }
    }

    fn shows_the_moment(&mut self, timeline: &timing::Timeline, at: f64) {
        let Some([from, to]) = self.across else {
            return;
        };

        if !(from..=to).contains(&at) {
            let half = (to - from) * 0.5;

            self.across = Some(held_within(
                [at - half, at + half],
                whole(timeline),
                LEAST_SECONDS_ACROSS,
            ));
        }
    }

    fn zooms_by_keys(&mut self, timeline: &timing::Timeline, pressed: Pressed, about: f64) {
        if pressed.zooms == 0 {
            return;
        }

        let whole = whole(timeline);
        let now = self.across.unwrap_or(whole);
        let times = ZOOMED_A_PRESS.powi(pressed.zooms);

        if let Some(across) = zoomed(now, whole, LEAST_SECONDS_ACROSS, (about, times)) {
            self.across = Some(across);
        }
    }

    pub(super) fn steps_along_the_ruler(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        (ruler, around): (&Response, Rect),
        timeline: &timing::Timeline,
    ) {
        aloud::told(ui, ruler, |node| {
            node.set_value(told(self.at));
            node.set_numeric_value(self.at);
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(timeline.lasts);
            node.set_orientation(Orientation::Horizontal);
        });
        aloud::ring(ui, ruler, around);

        let pressed = aloud::pressed(ui, ruler);
        let by = f64::from(pressed.goes.along()) * A_STEP
            + f64::from(pressed.adds.along() + pressed.pages) * A_LONG_STEP;

        let to = match pressed.ends_at {
            Some(End::First) => Some(0.0),
            Some(End::Last) => Some(timeline.lasts),
            None => (by != 0.0).then_some(self.at + by),
        };

        if let Some(to) = to.filter(|_| !bench.plays) {
            self.stands = true;
            self.plays = false;
            self.at = exact(to.clamp(0.0, timeline.lasts));
            self.shows_the_moment(timeline, self.at);
        }

        self.zooms_by_keys(timeline, pressed, self.at);

        let hand = bench.hand();

        if pressed.moves.right != 0
            && !bench.plays
            && let Some(document) = &mut bench.document
        {
            let to = timeline.lasts + f64::from(pressed.moves.right) * A_STEP;

            timing::ends_at(document, &timeline.cutscene, to, hand);
        }
    }
}
