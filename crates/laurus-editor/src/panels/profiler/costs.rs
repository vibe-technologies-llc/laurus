use egui::{Rect, ScrollArea, Sense, Ui, vec2};
use laurus_core::Doing;

use super::milliseconds;
use crate::{
    aloud, look,
    profiling::{Cost, Frame},
};

const WIDTH_OF_A_NUMBER: f32 = 64.0;
const PART_OF_A_NAME: f32 = 0.4;
const PART_OF_A_LANE: f32 = 0.2;
const LANE_BESIDE_A_NAME: f32 = 440.0;

pub fn show(ui: &mut Ui, costs: &[Cost], frame: &Frame) {
    let most = costs
        .iter()
        .filter(|cost| cost.doing == Doing::Working)
        .map(|cost| cost.alone)
        .fold(f64::EPSILON, f64::max);

    ScrollArea::vertical()
        .id_salt("costliest")
        .auto_shrink(false)
        .show_rows(ui, look::ROW, costs.len(), |ui, seen| {
            aloud::scrolls(ui, "Costliest of the frame");

            for cost in &costs[seen] {
                row(ui, cost, most, frame.took.as_secs_f64());
            }
        });
}

fn row(ui: &mut Ui, cost: &Cost, most: f64, frame: f64) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
    let within = rect.shrink2(vec2(look::PAD, 0.0));
    let has_room = within.width() >= LANE_BESIDE_A_NAME;

    let name = within.with_max_x(within.left() + (within.width() * PART_OF_A_NAME).round());
    let lane = Rect::from_min_size(
        name.right_top() + vec2(look::GAP, 0.0),
        vec2(
            if has_room {
                (within.width() * PART_OF_A_LANE).round()
            } else {
                0.0
            },
            within.height(),
        ),
    );

    let number = within.with_min_x(within.right() - WIDTH_OF_A_NUMBER);
    let track = Rect::from_center_size(rect.center(), vec2(0.0, look::SMALL))
        .with_min_x(lane.right() + if has_room { look::GAP } else { 0.0 })
        .with_max_x(number.left() - look::GAP);

    let (colour, waits) = match cost.doing {
        Doing::Working => (look::TEXT, ""),
        Doing::Waiting => (look::DIM, ", waiting and not working"),
    };
    let times = if cost.times > 1 {
        format!(" × {}", cost.times)
    } else {
        String::new()
    };

    look::band(ui, &response, look::Marked::Not);
    look::name(
        ui,
        name,
        &format!("{}{times}", look::spoken(cost.name)),
        colour,
    );

    if has_room {
        look::name(ui, lane, &cost.of, look::DIM);
    }

    if cost.doing == Doing::Working {
        look::share(ui, track, (cost.alone / most) as f32);
    }

    look::figure(ui, number, &milliseconds(cost.alone), colour);

    let told = format!(
        "{}{times}\n{}{waits}\n{:.1}% as long as the frame, without what ran inside it",
        look::spoken(cost.name),
        cost.of,
        100.0 * cost.alone / frame.max(f64::EPSILON)
    );

    aloud::line(
        ui,
        &response,
        &format!("{told}\n{}", milliseconds(cost.alone)),
    );
    response.on_hover_text(told);
}
