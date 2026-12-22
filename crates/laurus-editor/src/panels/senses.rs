use std::collections::BTreeSet;

use egui::{Color32, Painter, Rect, Vec2};
use laurus_render::Standing as InTheWorld;
use laurus_runtime::{Minded, Stage};
use laurus_scene::Id;

use super::{
    touch::Drawn,
    viewport::{
        AROUND_A_MARK, METRES_A_MARK_STANDS_OUT, MOST_OUTLINED, SHARE_OF_WHAT_IS_HIDDEN,
        colour_around,
    },
};
use crate::{
    bench::Bench,
    camera::Camera,
    face::stands_in_the_world,
    felt::Lines,
    glyph::Icon,
    look,
    minding::{Whose, whose},
    senses::{
        Kept, Remembered, lines_of_a_mind, lines_of_what_it_senses, lines_to_where_it_was_last,
        remembered,
    },
};

const GROUND_OF_A_MARK: f32 = 0.88;

impl Kept {
    const fn icon(self) -> Icon {
        match self {
            Self::SeenAt => Icon::Marks,
            Self::HeardAt => Icon::Sound,
            Self::GoesTo => Icon::Move,
        }
    }
}

fn mind_of(bench: &Bench, id: &Id) -> Option<Id> {
    match whose(bench.document.as_ref()?, Some(id))? {
        Whose::Minded(of) => Some(of),
        Whose::Walks(_) => None,
    }
}

fn minded(bench: &Bench, stage: &Stage) -> Vec<(Id, Minded)> {
    let of: BTreeSet<Id> = bench
        .chosen
        .iter()
        .take(MOST_OUTLINED)
        .filter_map(|id| mind_of(bench, id))
        .collect();

    of.into_iter()
        .filter_map(|id| {
            let minded = stage.mind_of(&id)?;

            Some((id, minded))
        })
        .collect()
}

fn paint_what_it_keeps(painter: &Painter, camera: &Camera, one: &Remembered, colour: Color32) {
    let Some(at) = camera.shows(one.at) else {
        return;
    };
    let within = Rect::from_center_size(at, Vec2::splat(AROUND_A_MARK * 2.0 + 2.0))
        .intersect(painter.clip_rect());

    if !within.is_positive() {
        return;
    }

    let within = stands_in_the_world(
        painter.ctx(),
        within,
        InTheWorld {
            ahead: (camera.ahead(one.at) as f32 - METRES_A_MARK_STANDS_OUT).max(f32::MIN_POSITIVE),
            left_behind: SHARE_OF_WHAT_IS_HIDDEN,
        },
    );
    let painter = painter.with_clip_rect(within);

    painter.circle(
        at,
        AROUND_A_MARK,
        look::UNDER_ALL.gamma_multiply(GROUND_OF_A_MARK),
        look::hairline(painter.ctx(), colour),
    );
    one.kept.icon().paint(&painter, at, colour);
}

pub fn paint(bench: &Bench, stage: &Stage, camera: &Camera, painter: &Painter) {
    let minded = minded(bench, stage);

    if minded.is_empty() {
        return;
    }

    let foremost = bench.foremost.as_ref().and_then(|id| mind_of(bench, id));
    let mut drawn = Drawn::seen_by(camera, painter.clip_rect());

    for (id, minded) in &minded {
        let colour = if foremost.as_ref() == Some(id) {
            look::ACCENT
        } else {
            colour_around(bench, id)
        };

        drawn.add_lines(lines_of_a_mind(minded), colour);
        drawn.add_lines(
            Lines {
                faint: lines_to_where_it_was_last(minded),
                ..Lines::default()
            },
            look::TEXT,
        );
        drawn.add_lines(
            Lines {
                plain: lines_of_what_it_senses(minded),
                ..Lines::default()
            },
            look::SUCCESS,
        );
    }

    drawn.paint(painter);

    for one in minded.iter().flat_map(|(_, minded)| remembered(minded)) {
        let colour = if one.is_now {
            look::SUCCESS
        } else {
            look::TEXT
        };

        paint_what_it_keeps(painter, camera, &one, colour);
    }
}
