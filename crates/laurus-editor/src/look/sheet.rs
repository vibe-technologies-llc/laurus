use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

const STEPS: u16 = 8;
const QUARTER: f32 = std::f32::consts::FRAC_PI_2;

fn corner_of(mesh: &mut Mesh, at: Pos2, inward: Vec2, radius: f32, pixel: f32, colour: Color32) {
    let middle = at + inward * radius;
    let first = mesh.vertices.len() as u32;

    mesh.colored_vertex(at - inward * pixel, colour);

    for step in 0..=STEPS {
        let (down, across) = (f32::from(step) / f32::from(STEPS) * QUARTER).sin_cos();

        let outward = vec2(-across * inward.x, -down * inward.y);

        mesh.colored_vertex(middle + outward * (radius + pixel * 0.5), colour);
        mesh.colored_vertex(
            middle + outward * (radius - pixel * 0.5),
            Color32::TRANSPARENT,
        );
    }

    for step in 0..u32::from(STEPS) {
        let [outer, inner] = [first + 1 + 2 * step, first + 2 + 2 * step];

        mesh.add_triangle(first, outer, outer + 2);
        mesh.add_triangle(outer, inner, outer + 2);
        mesh.add_triangle(inner, outer + 2, inner + 2);
    }
}

pub fn rounds_off(painter: &Painter, rect: Rect, radius: f32, colour: Color32) {
    let pixel = 1.0 / painter.pixels_per_point();
    let radius = radius.min(rect.width().min(rect.height()) * 0.5);
    let mut mesh = Mesh::default();

    if radius <= pixel {
        return;
    }

    for (x, across) in [(rect.left(), 1.0), (rect.right(), -1.0)] {
        for (y, down) in [(rect.top(), 1.0), (rect.bottom(), -1.0)] {
            corner_of(
                &mut mesh,
                pos2(x, y),
                vec2(across, down),
                radius,
                pixel,
                colour,
            );
        }
    }

    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use egui::{Color32, Mesh, pos2, vec2};

    use super::corner_of;

    #[test]
    fn a_corner_covers_what_lies_outside_its_arc_and_nothing_within_it() {
        let mut mesh = Mesh::default();
        let middle = pos2(18.0, 18.0);

        corner_of(
            &mut mesh,
            pos2(10.0, 10.0),
            vec2(1.0, 1.0),
            8.0,
            1.0,
            Color32::WHITE,
        );

        assert!(mesh.is_valid());

        for vertex in &mesh.vertices {
            let away = vertex.pos.distance(middle);

            if vertex.color == Color32::TRANSPARENT {
                assert!((away - 7.5).abs() < 1e-3);
            } else {
                assert!(away >= 8.0);
            }
        }
    }
}
