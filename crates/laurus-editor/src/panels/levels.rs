use egui::{Mesh, Painter, Rect, Shape, pos2, vec2};

use crate::look;

const POINTS_BETWEEN_LEVELS: f32 = 2.0;
const WIDTH_OF_A_LEVEL: f32 = 1.0;
const LEAST_OF_A_LEVEL: f32 = 0.5;

pub fn show(paint: &Painter, within: Rect, is_as_loud_as: impl Fn([f32; 2]) -> f32) {
    let first = (within.left() / POINTS_BETWEEN_LEVELS).ceil() as i32;
    let last = (within.right() / POINTS_BETWEEN_LEVELS).floor() as i32;
    let mut levels = Mesh::default();

    for at in first..last {
        let x = at as f32 * POINTS_BETWEEN_LEVELS;
        let half = is_as_loud_as([x, x + POINTS_BETWEEN_LEVELS]) * within.height() * 0.5;

        if half >= LEAST_OF_A_LEVEL {
            levels.add_colored_rect(
                Rect::from_center_size(
                    pos2(x + WIDTH_OF_A_LEVEL * 0.5, within.center().y),
                    vec2(WIDTH_OF_A_LEVEL, half * 2.0),
                ),
                look::DIM.gamma_multiply(0.5),
            );
        }
    }

    paint.add(Shape::mesh(levels));
}
