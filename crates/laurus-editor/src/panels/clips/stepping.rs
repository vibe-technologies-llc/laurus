use egui::{Rect, Response, Role, Ui, accesskit::Orientation, pos2, vec2};

use super::{
    Clips, goes_to, moves_the_keys, moves_the_mark,
    rows::{Laid, MARKS, said_of_a_mark, said_of_keys},
};
use crate::{
    along::{held_within, zoomed},
    aloud::{self, End, Pressed, Shown, Steps, Thing},
    bench::Bench,
    clipping::{Chosen, Row, Whose, thousandths},
    panels::timeline::{LEAST_SECONDS_ACROSS, told, whole_of},
};

const A_STEP: f64 = 0.1;
const A_LONG_STEP: f64 = 1.0;
const ZOOMED_A_PRESS: f64 = 1.25;
const HALF_A_SPOT: f32 = 7.0;

enum Is<'a> {
    Keys(&'a Row, f64),
    Row(&'a Row),
    Mark(usize),
    Marks,
}

struct Spot<'a> {
    place: usize,
    at: f64,
    rect: Rect,
    is: Is<'a>,
}

impl Spot<'_> {
    fn is_stood_on(&self, bench: &Bench) -> bool {
        let clipping = &bench.clipping;

        match (&self.is, &clipping.chosen) {
            (Is::Keys(row, at), Some(Chosen::Keys { whose, at: chosen })) => {
                row.whose == *whose && thousandths(*at) == *chosen
            }

            (Is::Mark(mark), Some(Chosen::Mark(chosen))) => mark == chosen,

            (Is::Row(row), None) => {
                matches!(&row.whose, Whose::Joint(joint) if clipping.joint.as_ref() == Some(joint))
            }

            _ => false,
        }
    }

    fn named(&self, laid: &Laid<'_>) -> String {
        match &self.is {
            Is::Keys(row, at) => {
                format!(
                    "{}: {}",
                    row.named,
                    said_of_keys(laid.sheet, &row.whose, *at)
                )
            }

            Is::Row(row) => format!("{}, no keys", row.named),
            Is::Mark(mark) => format!("{MARKS}: {}", said_of_a_mark(&laid.marks()[*mark])),
            Is::Marks => format!("{MARKS}, none"),
        }
    }

    fn is_chosen_now(&self, bench: &mut Bench) {
        match &self.is {
            Is::Keys(row, at) => bench.chooses_keys(row.whose.clone(), *at),
            Is::Mark(mark) => bench.clipping.chosen = Some(Chosen::Mark(*mark)),
            Is::Marks => {}

            Is::Row(row) => {
                bench.clipping.chosen = None;

                if let Whose::Joint(joint) = &row.whose {
                    bench.clipping.joint = Some(joint.clone());
                }
            }
        }
    }
}

fn spots<'a>(laid: &Laid<'a>) -> Vec<Spot<'a>> {
    let around = |at: f64, lane: Rect| {
        Rect::from_center_size(
            pos2(laid.scale.at(at), lane.center().y),
            vec2(HALF_A_SPOT * 2.0, lane.height()),
        )
    };
    let marks = laid.of_the_marks();

    let mut spots: Vec<Spot<'a>> = laid
        .marks()
        .iter()
        .enumerate()
        .map(|(at, mark)| Spot {
            place: 0,
            at: mark.seconds,
            rect: around(mark.seconds, marks),
            is: Is::Mark(at),
        })
        .collect();

    spots.sort_by(|one, other| one.at.total_cmp(&other.at));

    if spots.is_empty() {
        spots.push(Spot {
            place: 0,
            at: 0.0,
            rect: marks,
            is: Is::Marks,
        });
    }

    for (at, row) in laid.rows.iter().enumerate() {
        let lane = laid.of_a_row(at);

        if row.moments.is_empty() {
            spots.push(Spot {
                place: at + 1,
                at: 0.0,
                rect: lane,
                is: Is::Row(row),
            });
        }

        spots.extend(row.moments.iter().map(|moment| Spot {
            place: at + 1,
            at: *moment,
            rect: around(*moment, lane),
            is: Is::Keys(row, *moment),
        }));
    }

    spots
}

fn beside(spots: &[Spot<'_>], now: usize, steps: Steps) -> Option<usize> {
    let stood = &spots[now];

    if steps.right != 0 {
        return now
            .checked_add_signed(steps.right as isize)
            .filter(|to| spots.get(*to).is_some_and(|spot| spot.place == stood.place));
    }

    let place = stood.place.checked_add_signed(steps.down as isize)?;

    spots
        .iter()
        .enumerate()
        .filter(|(_, spot)| spot.place == place)
        .min_by(|(_, one), (_, other)| {
            (one.at - stood.at)
                .abs()
                .total_cmp(&(other.at - stood.at).abs())
        })
        .map(|(at, _)| at)
}

fn edge_of_the_row(spots: &[Spot<'_>], now: usize, end: End) -> Option<usize> {
    let is_beside = |spot: &Spot<'_>| spot.place == spots[now].place;

    match end {
        End::First => spots.iter().position(is_beside),
        End::Last => spots.iter().rposition(is_beside),
    }
}

impl Clips {
    pub(super) fn steps(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        stop: &Response,
        laid: &Laid<'_>,
    ) {
        let spots = spots(laid);
        let now = spots.iter().position(|spot| spot.is_stood_on(bench));

        let chosen = aloud::things(
            ui,
            stop,
            now.as_ref(),
            spots.iter().enumerate().map(|(at, spot)| Thing {
                of: at,
                shown: Shown::At(spot.rect.intersect(stop.rect)),
                is: Role::Button,
                name: spot.named(laid),
                is_chosen: Some(at) == now,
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
            (Some(now), Some(end)) => edge_of_the_row(&spots, now, end),
            (Some(now), None) if steps.are_any() => beside(&spots, now, steps),

            (Some(now), None) if pressed.pages != 0 => {
                aloud::after(spots.len(), Some(now), pressed.pages)
            }

            (None, end) if end.is_some() || steps.are_any() || pressed.pages != 0 => {
                Some(usize::from(spots.len() > 1))
            }

            _ => None,
        };

        if let Some(to) = chosen.or(goes).map(|to| &spots[to]) {
            to.is_chosen_now(bench);
            self.shows_the_moment(laid.sheet.lasts, to.at);
            ui.scroll_to_rect(to.rect, None);
        }

        self.zooms_by_keys(
            laid.sheet.lasts,
            pressed,
            now.map_or(bench.clipping.at, |now| spots[now].at),
        );

        let Some(stood) = now.map(|now| &spots[now]) else {
            return;
        };

        if pressed.opens {
            goes_to(bench, stood.at.clamp(0.0, laid.sheet.lasts));
        }

        if pressed.moves.right != 0 && !bench.plays {
            let to = stood.at + f64::from(pressed.moves.right) * A_STEP;

            self.shows_the_moment(laid.sheet.lasts, to);

            match &stood.is {
                Is::Keys(row, at) => {
                    let hand = bench.hand();
                    let was = match self.nudged {
                        Some((by, was)) if by == hand => was,
                        _ => thousandths(*at),
                    };

                    self.nudged = Some((hand, was));
                    moves_the_keys(bench, &row.whose, was, to);
                }

                Is::Mark(mark) => moves_the_mark(bench, *mark, to),
                Is::Row(_) | Is::Marks => {}
            }
        }
    }

    fn shows_the_moment(&mut self, lasts: f64, at: f64) {
        let Some([from, to]) = self.across else {
            return;
        };

        if !(from..=to).contains(&at) {
            let half = (to - from) * 0.5;

            self.across = Some(held_within(
                [at - half, at + half],
                whole_of(lasts),
                LEAST_SECONDS_ACROSS,
            ));
        }
    }

    fn zooms_by_keys(&mut self, lasts: f64, pressed: Pressed, about: f64) {
        if pressed.zooms == 0 {
            return;
        }

        let whole = whole_of(lasts);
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
        lasts: f64,
    ) {
        let at = bench.clipping.at;

        aloud::told(ui, ruler, |node| {
            node.set_value(told(at));
            node.set_numeric_value(at);
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(lasts);
            node.set_orientation(Orientation::Horizontal);
        });
        aloud::ring(ui, ruler, around);

        let pressed = aloud::pressed(ui, ruler);
        let by = f64::from(pressed.goes.along()) * A_STEP
            + f64::from(pressed.adds.along() + pressed.pages) * A_LONG_STEP;

        let to = match pressed.ends_at {
            Some(End::First) => Some(0.0),
            Some(End::Last) => Some(lasts),
            None => (by != 0.0).then_some(at + by),
        };

        if let Some(to) = to.filter(|_| !bench.plays) {
            goes_to(bench, to.clamp(0.0, lasts));
            self.shows_the_moment(lasts, bench.clipping.at);
        }

        self.zooms_by_keys(lasts, pressed, at);
    }
}
