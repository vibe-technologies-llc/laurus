use egui::{
    Color32, Context, Id, Key, Mesh, Modifiers, Painter, Popup, PopupCloseBehavior, Pos2, Rect,
    Response, RichText, Role, Sense, SetOpenCommand, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, lerp, pos2, remap, vec2,
};
use laurus_color::{Gamut, Hued, ImageDescription};

use crate::{
    colour::{Shades, hued, kept, lit, most_saturated_within},
    look,
    panels::inspector::three,
};

const CELLS: u32 = 24;
const HUES: u32 = 72;
const ROWS_OF_AN_EDGE: u32 = 48;
const WHOLE_TURN: f32 = 360.0;
const PARTS: [&str; 3] = ["Red", "Green", "Blue"];
const PAST_THE_PANEL: &str = "Paler here than it is: past BT.709";
const PAST_THE_DISPLAY: &str = "Paler than it is: past this display";
pub const ACROSS: f32 = 232.0;
pub const SHADES: &str = "Saturation and brightness";
pub const SWATCH: Vec2 = vec2(2.0 * look::CONTROL, look::CONTROL);
const MARK: f32 = 1.5;
const UNDER_A_MARK: f32 = 3.0;
const EDGE: f32 = 1.0;

#[derive(Clone, Copy, Default)]
struct Picking {
    held: [f64; 3],
    hued: Hued,
    is_dragged: bool,
    is_typed: bool,
}

#[derive(Clone, Copy, Default)]
struct GivenUp;

impl Picking {
    fn of(held: [f64; 3]) -> Self {
        Self {
            held,
            hued: hued(held),
            is_dragged: false,
            is_typed: false,
        }
    }

    fn follows(&mut self, held: [f64; 3]) {
        if held == self.held {
            return;
        }

        let before = self.hued;

        self.held = held;
        self.hued = hued(held);

        if self.hued.saturation == 0.0 {
            self.hued.degrees = before.degrees;
        }
    }

    fn picks(&mut self, hued: Hued) {
        self.hued = hued;
        self.held = kept(hued);
    }
}

pub fn is_given_up(context: &Context) -> bool {
    context
        .data_mut(|data| data.remove_temp::<GivenUp>(Id::NULL))
        .is_some()
}

pub fn show(
    ui: &mut Ui,
    held: [f64; 3],
    display: &ImageDescription,
    opens: bool,
) -> Option<[f64; 3]> {
    let shades = Shades::on(display)?;

    let swatch = swatch(ui, &shades, held);
    let popup = Popup::from_toggle_button_response(&swatch)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .gap(look::SMALL);

    let popup = if opens {
        swatch.scroll_to_me(None);
        popup.open_memory(SetOpenCommand::Bool(true))
    } else {
        popup
    };

    let salt = popup.get_id().with("picking");
    let mut picking = ui
        .data(|data| data.get_temp::<Picking>(salt))
        .unwrap_or_else(|| Picking::of(held));

    picking.follows(held);

    let shown = popup.show(|ui| picked(ui, &shades, &mut picking));

    ui.data_mut(|data| {
        if shown.is_some() {
            data.insert_temp(salt, picking);
        } else {
            data.remove_temp::<Picking>(salt);
        }
    });

    shown
        .and_then(|shown| shown.inner)
        .filter(|picked| *picked != held)
}

fn picked(ui: &mut Ui, shades: &Shades, picking: &mut Picking) -> Option<[f64; 3]> {
    ui.set_width(ACROSS);
    ui.spacing_mut().item_spacing.y = look::GAP;

    let before = picking.held;
    let square = shade_square(ui, shades, picking);
    let strip = hue_strip(ui, shades, picking);

    let typed = three(ui, picking.held, [0.0, 1.0], ("Colour", PARTS));

    if let Some(typed) = typed {
        picking.follows(typed);
    }

    legend(ui, shades, picking.held);

    let (is_down, gives_up) = ui.input(|input| {
        (
            input.pointer.any_down(),
            input.key_pressed(Key::Escape) && (picking.is_dragged || picking.is_typed),
        )
    });

    if gives_up {
        ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));

        if picking.is_dragged {
            ui.data_mut(|data| data.insert_temp(Id::NULL, GivenUp));
        }
    }

    let takes_hold = square.dragged() || strip.dragged() || typed.is_some();

    picking.is_dragged = is_down && !gives_up && (picking.is_dragged || takes_hold);
    picking.is_typed = ui.ctx().text_edit_focused();

    (picking.held != before).then_some(picking.held)
}

pub fn channels(held: [f64; 3]) -> String {
    held.map(|part| format!("{part:.2}")).join("  ")
}

fn swatch(ui: &mut Ui, shades: &Shades, held: [f64; 3]) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::CONTROL), Sense::click());
    let fill = if response.hovered() || response.is_pointer_button_down_on() {
        look::WINDOW
    } else {
        look::INPUT
    };
    let chip = Rect::from_min_size(
        rect.left_top() + Vec2::splat(look::TIGHT),
        SWATCH - Vec2::splat(2.0 * look::TIGHT),
    );

    let said = rect
        .with_min_x(chip.right() + look::GAP)
        .with_max_x(rect.right() - look::SMALL);

    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Pick a colour"));
    ui.painter().rect_filled(rect, look::ROUND, fill);
    ui.painter().rect(
        chip,
        look::TIGHT,
        shades.drawn(held),
        look::hairline(ui.ctx(), look::BORDER),
        StrokeKind::Inside,
    );
    look::name(ui, said, &channels(held), look::TEXT);
    look::ring(ui, &response, rect);

    let response = response.on_hover_text(held.map(|part| part.to_string()).join("  "));

    if shades.panel.holds(held) {
        return response;
    }

    let corner = chip.right_top();
    let mark = vec![
        corner,
        corner - vec2(look::PAD, 0.0),
        corner + vec2(0.0, look::PAD),
    ];

    ui.painter().add(Shape::convex_polygon(
        mark,
        look::WARNING,
        look::hairline(ui.ctx(), look::UNDER_ALL),
    ));

    response.on_hover_text(PAST_THE_PANEL)
}

fn held_at(response: &Response) -> Option<[f64; 2]> {
    let is_held = response.dragged() || response.drag_stopped();
    let is_given_up = response.ctx.input(|input| input.key_pressed(Key::Escape));

    let rect = response.rect;
    let at = response
        .interact_pointer_pos()
        .filter(|_| is_held && !is_given_up)?;

    Some([
        f64::from(((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0)),
        f64::from(((at.y - rect.top()) / rect.height()).clamp(0.0, 1.0)),
    ])
}

fn shade_square(ui: &mut Ui, shades: &Shades, picking: &mut Picking) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ACROSS, ACROSS * 0.75), Sense::DRAG);

    look::named_as(ui, &response, Role::Slider, SHADES);

    if let Some([across, down]) = held_at(&response) {
        picking.picks(Hued {
            saturation: across,
            value: 1.0 - down,
            ..picking.hued
        });
    }

    let Hued {
        degrees,
        saturation,
        value,
    } = picking.hued;
    let painter = ui.painter_at(rect);
    let at = |saturation: f64, value: f64| {
        pos2(
            lerp(rect.x_range(), saturation as f32),
            lerp(rect.bottom()..=rect.top(), value as f32),
        )
    };

    painter.add(cells([CELLS; 2], |[across, down]| {
        let [saturation, value] = [across, 1.0 - down];

        let colour = shades.drawn(lit(Hued {
            degrees,
            saturation,
            value,
        }));

        (at(saturation, value), colour)
    }));

    for (gamut, is_dashed) in edges(shades) {
        let edge: Vec<Pos2> = (0..=ROWS_OF_AN_EDGE)
            .map(|row| f64::from(row) / f64::from(ROWS_OF_AN_EDGE))
            .map(|value| at(most_saturated_within(gamut, degrees, value), value))
            .collect();

        outline(&painter, &edge, is_dashed);
    }

    let picked = at(saturation, value);

    painter.circle(
        picked,
        look::GAP,
        shades.drawn(picking.held),
        Stroke::new(UNDER_A_MARK, look::UNDER_ALL),
    );
    painter.circle_stroke(picked, look::GAP, Stroke::new(MARK, look::BRIGHT));

    response
}

fn hue_strip(ui: &mut Ui, shades: &Shades, picking: &mut Picking) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ACROSS, look::SPACE), Sense::DRAG);

    look::named_as(ui, &response, Role::Slider, "Hue");

    if let Some([across, _]) = held_at(&response) {
        picking.picks(Hued {
            degrees: across * f64::from(WHOLE_TURN),
            ..picking.hued
        });
    }

    ui.painter().add(cells([HUES, 1], |[across, down]| {
        let purest = Hued {
            degrees: across * f64::from(WHOLE_TURN),
            saturation: 1.0,
            value: 1.0,
        };
        let at = pos2(
            lerp(rect.x_range(), across as f32),
            lerp(rect.y_range(), down as f32),
        );

        (at, shades.drawn(lit(purest)))
    }));

    let x = remap(
        picking.hued.degrees as f32,
        0.0..=WHOLE_TURN,
        rect.x_range(),
    )
    .clamp(rect.left() + look::SMALL, rect.right() - look::SMALL);
    let mark = Rect::from_center_size(pos2(x, rect.center().y), vec2(look::PAD, rect.height()));

    for (wide, colour) in [(UNDER_A_MARK, look::UNDER_ALL), (MARK, look::BRIGHT)] {
        ui.painter().rect_stroke(
            mark,
            look::TIGHT,
            Stroke::new(wide, colour),
            StrokeKind::Middle,
        );
    }

    response
}

fn cells([across, down]: [u32; 2], corner: impl Fn([f64; 2]) -> (Pos2, Color32)) -> Mesh {
    let mut mesh = Mesh::default();

    for row in 0..=down {
        for column in 0..=across {
            let (at, colour) = corner([
                f64::from(column) / f64::from(across),
                f64::from(row) / f64::from(down),
            ]);

            mesh.colored_vertex(at, colour);
        }
    }

    for row in 0..down {
        for column in 0..across {
            let first = row * (across + 1) + column;
            let below = first + across + 1;

            mesh.add_triangle(first, first + 1, below);
            mesh.add_triangle(first + 1, below, below + 1);
        }
    }

    mesh
}

fn edges(shades: &Shades) -> impl Iterator<Item = (&Gamut, bool)> {
    let display = (shades.display != shades.panel).then_some((&shades.display, true));

    [(&shades.panel, false)].into_iter().chain(display)
}

fn outline(painter: &Painter, along: &[Pos2], is_dashed: bool) {
    let [under, over] = [
        Stroke::new(UNDER_A_MARK, look::UNDER_ALL),
        Stroke::new(EDGE, look::BRIGHT),
    ];

    if is_dashed {
        for stroke in [under, over] {
            painter.extend(Shape::dashed_line(along, stroke, look::GAP, look::SMALL));
        }
    } else {
        for stroke in [under, over] {
            painter.add(Shape::line(along.to_vec(), stroke));
        }
    }
}

fn legend(ui: &mut Ui, shades: &Shades, held: [f64; 3]) {
    ui.horizontal(|ui| {
        let is_alone = shades.display == shades.panel;

        for (_, is_dashed) in edges(shades) {
            let (rect, _) =
                ui.allocate_exact_size(vec2(look::SECTION, look::SMALL_TYPE), Sense::hover());
            let said = match (is_dashed, is_alone) {
                (true, _) => "This display",
                (false, true) => "BT.709 and this display",
                (false, false) => "BT.709",
            };

            outline(
                ui.painter(),
                &[rect.left_center(), rect.right_center()],
                is_dashed,
            );
            ui.label(RichText::new(said).small().color(look::QUIET));
        }
    });

    let (said, colour) = if !shades.display.holds(held) {
        (PAST_THE_DISPLAY, look::WARNING)
    } else if !shades.panel.holds(held) {
        (PAST_THE_PANEL, look::WARNING)
    } else {
        ("Shown as it is", look::QUIET)
    };

    ui.label(RichText::new(said).small().color(colour));
}
