use egui::{DragValue, Id as Salt, Rect, RichText, Role, ScrollArea, Sense, Ui, vec2};
use laurus_asset::{
    Figure,
    figure::{
        FARTHEST, FARTHEST_PIVOT, FEWEST_PIXELS_A_METRE, Hinge, Hung, MOST_DEGREES,
        MOST_JOINTS_OF_A_PIECE, MOST_NITS, MOST_PIXELS_A_METRE, SMALLEST, Shown, may_name_a_part,
    },
};
use laurus_core::FARTHEST_ORDER_OF_A_PIECE;

use super::{headline_in, material::name_of, picker, within};
use crate::{
    aloud::{self, End, Shown as ShownAs, Thing},
    bench::{Ask, Bench},
    document::Hand,
    figuring::{CHANGES_A_FIGURE, Part, REMOVES_A_JOINT},
    glyph::Icon,
    look,
    panels::canvas::side::{aside, choose, name_row, row, title, told},
};

pub const TITLE: &str = "Figure";
pub const PARTS: &str = "Joints and pieces";
pub const CLOSES_IT: &str = "Close the figure";
pub const FINDS_IT: &str = "Show the figure among the files";
pub const ADDS: &str = "Add a joint";
pub const REMOVES: &str = "Remove the joint";
pub const MOVES_ALONE: &str = "Moves alone";
const WHAT_IT_IS: &str = "Where its joints and pieces lie at rest. What is changed shows once the scene is saved; how it moves is keyed in the Clips pane.";
const WHAT_MOVES_ALONE: &str = "What hangs from the joint stays where it is as the joint is moved, which sets what it turns about";
const NOTHING_ABOVE: &str = "Nothing";
const NOT_BENT: &str = "Nothing";
const INDENT: f32 = 10.0;
const MOST_INDENTED: usize = 8;
const LABEL_SHARE: f32 = 0.36;
const WIDEST_LABEL: f32 = 112.0;
const FASTEST_DRAG: f64 = 0.01;
const DEGREES_A_POINT: f64 = 0.5;
const PIXELS_A_POINT: f64 = 1.0;
const DIGITS: usize = 4;
const IN_ITS_MIDDLE: [f64; 2] = [0.5; 2];
const A_SIZE_TO_BEGIN_WITH: [f64; 2] = [1.0; 2];
const ACROSS_AND_UP: [&str; 2] = ["across", "up"];
const WIDE_AND_HIGH: [&str; 2] = ["wide", "high"];

struct Listed {
    part: Part,
    depth: usize,
    told: String,
}

struct Number<'a> {
    said: &'a str,
    speed: f64,
    limits: [f64; 2],
}

struct Asked<'a> {
    bench: &'a mut Bench,
    hand: Hand,
}

impl Asked<'_> {
    fn by_hand(&mut self, with: impl FnOnce(&mut Figure)) {
        self.bench
            .changes_the_figure(CHANGES_A_FIGURE, Some(self.hand), with);
    }

    fn at_once(&mut self, with: impl FnOnce(&mut Figure)) {
        self.bench.changes_the_figure(CHANGES_A_FIGURE, None, with);
    }
}

fn listed(figure: &Figure) -> Vec<Listed> {
    let depth_of = |joint: &str| {
        let mut depth = 0;
        let mut above = figure.joints[joint].under.as_ref();

        while let Some(name) = above.filter(|_| depth < figure.joints.len()) {
            above = figure
                .joints
                .get(name)
                .and_then(|hinge| hinge.under.as_ref());
            depth += 1;
        }

        depth
    };
    let joints = figure
        .joints_from_the_top()
        .unwrap_or_default()
        .into_iter()
        .map(|joint| Listed {
            depth: depth_of(joint),
            told: figure.joints[joint].under.as_ref().map_or_else(
                || format!("Joint {joint}"),
                |under| format!("Joint {joint}, hung from {under}"),
            ),
            part: Part::Joint(joint.to_owned()),
        });

    let mut pieces: Vec<(&String, &Hung)> = figure.pieces.iter().collect();

    pieces.sort_by_key(|(_, piece)| -piece.order);

    let pieces = pieces.into_iter().map(|(name, piece)| Listed {
        depth: 0,
        told: format!("Piece {name}, order {}", piece.order),
        part: Part::Piece(name.clone()),
    });

    joints.chain(pieces).collect()
}

const fn icon_of(part: &Part) -> Icon {
    match part {
        Part::Joint(_) => Icon::Pose,
        Part::Piece(_) => Icon::Picture,
    }
}

fn paints(ui: &Ui, rect: Rect, listed: &Listed, is_chosen: bool) {
    if is_chosen {
        ui.painter().rect_filled(rect, 0.0, look::CHOSEN);
    } else if ui.rect_contains_pointer(rect) {
        ui.painter().rect_filled(rect, 0.0, look::RAISED);
    }

    let indent = listed.depth.min(MOST_INDENTED) as f32 * INDENT;
    let within = rect.shrink2(vec2(look::PAD, 0.0));

    let within = within.with_min_x(within.left() + indent);

    let colour = if is_chosen { look::TEXT } else { look::QUIET };

    icon_of(&listed.part).paint(
        ui.painter(),
        within.left_center() + vec2(look::ICON * 0.5, 0.0),
        look::QUIET,
    );
    look::name(
        ui,
        within.with_min_x(within.left() + look::ICON + look::GAP),
        listed.part.name(),
        colour,
    );
}

fn lists(ui: &mut Ui, bench: &mut Bench, parts: &[Listed]) {
    let high = parts.len() as f32 * look::ROW;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let of_a_row = |place: usize| {
        let top = all.top() + place as f32 * look::ROW;

        Rect::from_x_y_ranges(all.x_range(), top..=top + look::ROW)
    };

    let stop = aloud::stop(ui, all, "parts", PARTS);
    let pressed_on = ui.interact(all, ui.scope_id().with("parts pressed"), Sense::CLICK);
    let now = bench
        .part_of_the_figure()
        .and_then(|chosen| parts.iter().position(|listed| listed.part == *chosen));

    for (place, listed) in parts.iter().enumerate() {
        if ui.is_rect_visible(of_a_row(place)) {
            paints(ui, of_a_row(place), listed, now == Some(place));
        }
    }

    let clicked = pressed_on
        .interact_pointer_pos()
        .filter(|_| pressed_on.clicked())
        .map(|at| ((at.y - all.top()) / look::ROW) as usize);

    if clicked.is_some() {
        aloud::is_pressed_into(&stop);
    }

    let asked = aloud::things(
        ui,
        &stop,
        now.as_ref(),
        parts.iter().enumerate().map(|(place, listed)| Thing {
            of: place,
            shown: ShownAs::At(of_a_row(place)),
            is: Role::ListItem,
            name: listed.told.clone(),
            is_chosen: now == Some(place),
        }),
    );
    let pressed = aloud::pressed(ui, &stop);

    let stepped = match (pressed.ends_at, pressed.goes.down + pressed.pages) {
        (Some(End::First), _) => Some(0),
        (Some(End::Last), _) => parts.len().checked_sub(1),
        (None, 0) => None,
        (None, by) => aloud::after(parts.len(), now, by),
    };

    aloud::stands_at(ui, &stop, Some(now.map_or(all, of_a_row)));
    aloud::ring(ui, &stop, all);

    if let Some(place) = clicked.or(asked).or(stepped)
        && let Some(listed) = parts.get(place)
    {
        bench.figuring.chosen = Some(listed.part.clone());

        if clicked.is_none() {
            ui.scroll_to_rect(of_a_row(place), None);
        }
    }
}

impl Number<'_> {
    fn field(&self, ui: &mut Ui, wide: f32, held: &mut f64) -> bool {
        let given = look::number(
            ui,
            wide,
            DragValue::new(held)
                .speed(self.speed)
                .range(self.limits[0]..=self.limits[1])
                .max_decimals(DIGITS)
                .update_while_editing(false),
        );

        look::named_as(ui, &given, Role::SpinButton, self.said);
        given.changed()
    }

    fn row(&self, ui: &mut Ui, wide: f32, held: f64) -> Option<f64> {
        let mut number = held;

        row(ui, self.said, wide, |ui| {
            self.field(ui, ui.available_width(), &mut number)
        })
        .then_some(number)
    }

    fn two(&self, ui: &mut Ui, wide: f32, held: [f64; 2], names: [&str; 2]) -> Option<[f64; 2]> {
        let mut two = held;

        let is_changed = row(ui, self.said, wide, |ui| {
            let each = (ui.available_width() - look::GAP) * 0.5;

            two.iter_mut()
                .zip(names)
                .map(|(part, name)| {
                    let said = format!("{} {name}", self.said);

                    Number {
                        said: &said,
                        speed: self.speed,
                        limits: self.limits,
                    }
                    .field(ui, each, part)
                })
                .fold(false, |any, changed| any | changed)
        });

        is_changed.then_some(two)
    }
}

const fn metres(said: &str) -> Number<'_> {
    Number {
        said,
        speed: FASTEST_DRAG,
        limits: [-FARTHEST, FARTHEST],
    }
}

const TURNED: Number<'_> = Number {
    said: "Turned",
    speed: DEGREES_A_POINT,
    limits: [-MOST_DEGREES, MOST_DEGREES],
};

fn names_the_part(ui: &mut Ui, bench: &mut Bench, figure: &Figure, part: &Part, wide: f32) {
    let name = part.name();

    let given = name_row(
        ui,
        Salt::unique("name of a part of a figure").with(part),
        wide,
        name,
        |typed| {
            let is_taken = match part {
                Part::Joint(_) => figure.joints.contains_key(typed),
                Part::Piece(_) => figure.pieces.contains_key(typed),
            };

            if !may_name_a_part(typed) {
                Some("Up to 64 letters with no colon among them".to_owned())
            } else {
                (is_taken && typed != name).then(|| "Another is called that".to_owned())
            }
        },
    );

    if let Some(anew) = given {
        bench.renames_the_part(&anew);
    }
}

fn joint_rows(
    ui: &mut Ui,
    asked: &mut Asked<'_>,
    (figure, name, hinge): (&Figure, &str, &Hinge),
    wide: f32,
) {
    let held = hinge.under.clone().unwrap_or_default();
    let mut under = held.clone();
    let mut may_hang_from = vec![""];

    may_hang_from.extend(figure.joints_it_may_hang_from(name));

    row(ui, "Hangs from", wide, |ui| {
        choose(ui, "hangs from", &mut under, &may_hang_from, NOTHING_ABOVE);
    });

    if under != held {
        asked.at_once(|figure| {
            figure.hangs_a_joint_from(name, Some(under.as_str()).filter(|under| !under.is_empty()));
        });
    }

    let mut moves_alone = asked.bench.figuring.moves_alone;

    row(ui, MOVES_ALONE, wide, |ui| {
        look::switch(ui, &mut moves_alone, MOVES_ALONE).on_hover_text(WHAT_MOVES_ALONE)
    });
    asked.bench.figuring.moves_alone = moves_alone;

    let at = metres("Lies at").two(ui, wide, hinge.at, ACROSS_AND_UP);
    let turned = TURNED.row(ui, wide, hinge.turned);

    if at.is_some() || turned.is_some() {
        let at = at.unwrap_or(hinge.at);
        let turned = turned.unwrap_or(hinge.turned);

        asked.by_hand(|figure| {
            if moves_alone {
                figure.moves_a_joint_alone(name, at, turned);
            } else if let Some(hinge) = figure.joints.get_mut(name) {
                (hinge.at, hinge.turned) = (at, turned);
            }
        });
    }

    let has_another = hinge.under.is_some()
        || figure
            .pieces
            .values()
            .all(|piece| piece.joints.iter().any(|joint| joint != name));

    if ui
        .add_enabled(
            has_another,
            egui::Button::new((Icon::Delete.atom(), REMOVES)),
        )
        .on_hover_text("What hangs from it hangs from the one above from now on, where it is")
        .on_disabled_hover_text("Pieces hang from it, and it hangs from nothing")
        .clicked()
    {
        asked
            .bench
            .changes_the_figure(REMOVES_A_JOINT, None, |figure| figure.removes_a_joint(name));
    }
}

fn chain_rows(
    ui: &mut Ui,
    asked: &mut Asked<'_>,
    (figure, name, piece): (&Figure, &str, &Hung),
    wide: f32,
) {
    let all: Vec<&str> = figure.joints.keys().map(String::as_str).collect();
    let mut chain = piece.joints.clone();

    if let Some(first) = chain.first_mut() {
        row(ui, "Hangs from", wide, |ui| {
            choose(ui, "piece hangs from", first, &all, "");
        });
    }

    if chain != piece.joints {
        chain.truncate(1);
    }

    for place in 1..MOST_JOINTS_OF_A_PIECE {
        let Some(before) = chain.get(place - 1).cloned() else {
            break;
        };
        let below: Vec<&str> = [""]
            .into_iter()
            .chain(
                figure
                    .joints
                    .iter()
                    .filter(|(_, hinge)| hinge.under.as_ref() == Some(&before))
                    .map(|(joint, _)| joint.as_str()),
            )
            .collect();

        if below.len() == 1 {
            break;
        }

        let held = chain.get(place).cloned().unwrap_or_default();
        let mut bends = held.clone();
        let said = if place == 1 {
            "Bends about"
        } else {
            "And about"
        };

        row(ui, said, wide, |ui| {
            choose(
                ui,
                &format!("bends about {place}"),
                &mut bends,
                &below,
                NOT_BENT,
            );
        });

        if bends != held {
            chain.truncate(place);
            chain.extend(Some(bends).filter(|bends| !bends.is_empty()));
        }
    }

    if chain != piece.joints {
        asked.at_once(|figure| figure.hangs_a_piece_from(name, chain));
    }
}

fn said_of_what_is_shown(shown: &Shown) -> String {
    let of = &shown.picture;

    match (&shown.slice, shown.within) {
        (Some(slice), _) => format!("{slice} of {of}"),

        (None, Some([left, top, wide, high])) => {
            format!("{wide} × {high} pixels of {of} from {left}, {top}")
        }

        (None, None) => of.clone(),
    }
}

fn optional(
    ui: &mut Ui,
    (said, number, names): (&str, Number<'_>, [&str; 2]),
    (held, begins): (Option<[f64; 2]>, [f64; 2]),
    wide: f32,
) -> Option<(Option<[f64; 2]>, bool)> {
    let mut is_said = held.is_some();

    let is_turned = row(ui, said, wide, |ui| {
        look::switch(ui, &mut is_said, said).changed()
    });

    if is_turned {
        return Some((is_said.then_some(begins), false));
    }

    number
        .two(ui, wide, held?, names)
        .map(|given| (Some(given), true))
}

fn piece_rows(
    ui: &mut Ui,
    asked: &mut Asked<'_>,
    (figure, name, piece): (&Figure, &str, &Hung),
    wide: f32,
) {
    let farthest = f64::from(FARTHEST_ORDER_OF_A_PIECE);
    let order = Number {
        said: "Order",
        speed: 0.1,
        limits: [-farthest, farthest],
    }
    .row(ui, wide, piece.order.into());

    if let Some(order) = order {
        change_of(asked, name, true, |piece| {
            piece.order = order.round() as i32
        });
    }

    chain_rows(ui, asked, (figure, name, piece), wide);

    if let Some(at) = metres("Lies at").two(ui, wide, piece.at, ACROSS_AND_UP) {
        change_of(asked, name, true, |piece| piece.at = at);
    }

    if let Some(turned) = TURNED.row(ui, wide, piece.turned) {
        change_of(asked, name, true, |piece| piece.turned = turned);
    }

    told(ui, "Shows", wide, &said_of_what_is_shown(&piece.shows));

    let pivot = Number {
        said: "Turns about",
        speed: FASTEST_DRAG,
        limits: [-FARTHEST_PIVOT, FARTHEST_PIVOT],
    };
    let size = Number {
        said: "Metres",
        speed: FASTEST_DRAG,
        limits: [SMALLEST, FARTHEST],
    };

    if let Some((pivot, by_hand)) = optional(
        ui,
        ("Pivot of its own", pivot, ACROSS_AND_UP),
        (piece.shows.pivot, IN_ITS_MIDDLE),
        wide,
    ) {
        change_of(asked, name, by_hand, |piece| piece.shows.pivot = pivot);
    }

    if let Some((size, by_hand)) = optional(
        ui,
        ("Size of its own", size, WIDE_AND_HIGH),
        (piece.shows.size, A_SIZE_TO_BEGIN_WITH),
        wide,
    ) {
        change_of(asked, name, by_hand, |piece| piece.shows.size = size);
    }

    for (other, shown) in &piece.others {
        told(ui, other, wide, &said_of_what_is_shown(shown));
    }
}

fn change_of(asked: &mut Asked<'_>, name: &str, by_hand: bool, with: impl FnOnce(&mut Hung)) {
    let does = |figure: &mut Figure| {
        if let Some(piece) = figure.pieces.get_mut(name) {
            with(piece);
        }
    };

    if by_hand {
        asked.by_hand(does);
    } else {
        asked.at_once(does);
    }
}

fn whole_rows(ui: &mut Ui, asked: &mut Asked<'_>, figure: &Figure, wide: f32) {
    let pixels = Number {
        said: "Pixels a metre",
        speed: PIXELS_A_POINT,
        limits: [FEWEST_PIXELS_A_METRE, MOST_PIXELS_A_METRE],
    }
    .row(ui, wide, figure.pixels_a_metre);
    let nits = Number {
        said: "Glows at",
        speed: PIXELS_A_POINT,
        limits: [0.0, MOST_NITS],
    }
    .row(ui, wide, figure.nits);

    let mut nearest = figure.nearest;

    let is_turned = row(ui, "Hard pixels", wide, |ui| {
        look::switch(ui, &mut nearest, "Hard pixels").changed()
    });

    if let Some(pixels) = pixels {
        asked.by_hand(|figure| figure.pixels_a_metre = pixels);
    }

    if let Some(nits) = nits {
        asked.by_hand(|figure| figure.nits = nits);
    }

    if is_turned {
        asked.at_once(|figure| figure.nearest = nearest);
    }

    aside(ui, "Choose a joint or a piece to change where it lies");
}

fn heading(ui: &mut Ui, file: &str) -> [bool; 2] {
    let row = ui.available_rect_before_wrap();
    let row = row.with_max_y(row.top() + look::SECTION);
    let buttons = row.with_min_x(row.right() - 2.0 * look::CONTROL - look::TIGHT);

    headline_in(
        ui,
        ui.available_width() - buttons.width() - look::SMALL,
        Icon::Person,
        TITLE,
    );

    let pressed = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(buttons)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                [(Icon::Folder, FINDS_IT), (Icon::Remove, CLOSES_IT)].map(|(icon, said)| {
                    look::icon_button(ui, icon, said)
                        .on_hover_text(said)
                        .clicked()
                })
            },
        )
        .inner;

    ui.add(egui::Label::new(RichText::new(file).small().color(look::QUIET)).truncate())
        .on_hover_text(name_of(file));

    pressed
}

fn rows_of_the_part(ui: &mut Ui, bench: &mut Bench, figure: &Figure) {
    let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);
    let hand = bench.hand();
    let part = bench.part_of_the_figure().cloned();

    match part {
        None => {
            title(ui, "As a whole");
            whole_rows(ui, &mut Asked { bench, hand }, figure, wide);
        }

        Some(part) => {
            title(
                ui,
                match part {
                    Part::Joint(_) => "Joint",
                    Part::Piece(_) => "Piece",
                },
            );
            names_the_part(ui, bench, figure, &part, wide);

            let mut asked = Asked { bench, hand };

            match &part {
                Part::Joint(name) => {
                    if let Some(hinge) = figure.joints.get(name) {
                        joint_rows(ui, &mut asked, (figure, name, hinge), wide);
                    }
                }

                Part::Piece(name) => {
                    if let Some(piece) = figure.pieces.get(name) {
                        piece_rows(ui, &mut asked, (figure, name, piece), wide);
                    }
                }
            }
        }
    }
}

pub fn show(ui: &mut Ui, bench: &mut Bench) {
    let Some((file, figure)) = bench
        .figure_open()
        .map(|(file, figure)| (file.to_owned(), figure.clone()))
    else {
        return;
    };
    let mut pressed = [false; 2];

    ui.spacing_mut().scroll.floating_allocated_width = 0.0;

    ScrollArea::vertical()
        .id_salt("figure")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            within(ui, look::GAP, |ui| {
                pressed = heading(ui, &file);
                ui.label(RichText::new(WHAT_IT_IS).small().color(look::QUIET));
            });

            lists(ui, bench, &listed(&figure));

            within(ui, look::PAD, |ui| {
                if ui
                    .button((Icon::Add.atom(), ADDS))
                    .on_hover_text("It hangs from the joint that is chosen")
                    .clicked()
                {
                    bench.adds_a_joint();
                }

                rows_of_the_part(ui, bench, &figure);
            });
        });

    let hand = bench.hand();

    if picker::is_given_up(ui.ctx())
        && let Some(document) = &mut bench.document
    {
        document.takes_back(hand);
    }

    match pressed {
        [true, _] => bench.asks.push(Ask::Reveal(file)),
        [_, true] => bench.figuring.open = None,
        _ => {}
    }
}
