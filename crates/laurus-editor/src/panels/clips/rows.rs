use egui::{
    Color32, CursorIcon, FontId, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
    pos2, vec2,
};
use laurus_runtime::Stage;
use laurus_scene::{MarkOfAClip, Onward};

use super::{Clips, Held, sets_keys};
use crate::{
    along::Scale,
    aloud,
    bench::Bench,
    clipping::{
        Chosen, EASES_KEYS, Row, Sheet, Whose, copied_from, eases_keys, moment_of, thousandths,
    },
    look,
    panels::timeline::{
        NEAR_ENOUGH_TO_SNAP, PITCH, SMOOTHS, diamond, past_the_end, said_of_a_way, told, whole_of,
    },
};

pub const JOINTS: &str = "Joints of the clip";
pub const MARKS: &str = "Marks";
const INDENT: f32 = 8.0;
const MOST_INDENTED: u16 = 6;
const NARROWEST_NAMED: f32 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Under<'a> {
    Key(&'a Row, f64),
    Row(&'a Row),
    Mark(usize, &'a MarkOfAClip),
    Marks,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
enum Menu {
    OfKeys(Whose, u32),
    OfAMark,
    ToSet(f64),
}

pub struct Laid<'a> {
    pub sheet: &'a Sheet,
    pub rows: &'a [Row],
    pub scale: Scale,
    pub drawn_in: Rect,
}

impl<'a> Laid<'a> {
    fn lane(&self, place: usize) -> Rect {
        Rect::from_min_size(
            pos2(
                self.drawn_in.left(),
                self.drawn_in.top() + place as f32 * PITCH,
            ),
            vec2(self.drawn_in.width(), PITCH),
        )
    }

    pub fn of_the_marks(&self) -> Rect {
        self.lane(0)
    }

    pub fn of_a_row(&self, row: usize) -> Rect {
        self.lane(row + 1)
    }

    pub fn marks(&self) -> &'a [MarkOfAClip] {
        self.sheet
            .clip
            .as_ref()
            .map_or(&[], |clip| clip.marks.as_slice())
    }

    fn under(&self, pointer: Pos2) -> Under<'a> {
        let near = |at: f64| {
            let away = (self.scale.at(at) - pointer.x).abs();

            (away <= NEAR_ENOUGH_TO_SNAP + 1.0).then_some(away)
        };

        if self.of_the_marks().y_range().contains(pointer.y) {
            return self
                .marks()
                .iter()
                .enumerate()
                .filter_map(|(at, mark)| Some((at, mark, near(mark.seconds)?)))
                .min_by(|(.., one), (.., other)| one.total_cmp(other))
                .map_or(Under::Marks, |(at, mark, _)| Under::Mark(at, mark));
        }

        let place = ((pointer.y - self.drawn_in.top()) / PITCH).floor() as usize;
        let Some(row) = place.checked_sub(1).and_then(|row| self.rows.get(row)) else {
            return Under::Nothing;
        };

        row.moments
            .iter()
            .filter_map(|at| Some((*at, near(*at)?)))
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map_or(Under::Row(row), |(at, _)| Under::Key(row, at))
    }
}

pub fn said_of_a_mark(mark: &MarkOfAClip) -> String {
    format!("{} at {}", mark.tells, told(mark.seconds))
}

pub fn said_of_keys(sheet: &Sheet, whose: &Whose, at: f64) -> String {
    let goes = sheet
        .clip
        .as_ref()
        .and_then(|clip| moment_of(clip, whose, thousandths(at)))
        .map_or("", said_of_a_way);

    format!("at {}, {}", told(at), goes.to_lowercase())
}

impl Clips {
    pub(super) fn rows(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        (stage, sheet): (&Stage, &Sheet),
        (scale, labels, shown_in): (Scale, f32, Rect),
    ) {
        let rows = sheet.rows(self.only_keyed, &bench.clipping);
        let high = ((rows.len() + 1) as f32 * PITCH).max(shown_in.height());
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        let (said_in, drawn_in) = all.split_left_right_at_x(all.left() + labels);

        let laid = Laid {
            sheet,
            rows: &rows,
            scale,
            drawn_in,
        };
        let stop = aloud::stop(ui, drawn_in, "stop", JOINTS);
        let named = ui.interact(said_in, ui.scope_id().with("names"), Sense::CLICK);
        let drawn = ui.interact(
            drawn_in,
            ui.scope_id().with("drawn"),
            Sense::CLICK | Sense::DRAG,
        );
        let pointer = ui.input(|input| input.pointer.interact_pos());

        let pointed = pointer
            .filter(|_| drawn.contains_pointer() && self.held.is_none())
            .map_or(Under::Nothing, |at| laid.under(at));

        if drawn.clicked() || drawn.drag_started() {
            aloud::is_pressed_into(&stop);
        }

        self.is_gone_through |= stop.has_focus();
        past_the_end(ui, drawn_in, scale, sheet.lasts);
        painted(ui, bench, &laid, (said_in, &named), &pointed);

        if named.clicked()
            && let Some(at) = named.interact_pointer_pos()
        {
            chooses_a_row(bench, &laid, at.y);
        }

        if named.contains_pointer() {
            let scrolled = ui.input(|input| input.smooth_scroll_delta().y);

            ui.scroll_with_delta(vec2(0.0, scrolled));
        }

        if let Some(at) = pointer {
            if self.held.is_none() && matches!(pointed, Under::Key(..) | Under::Mark(..)) {
                ui.set_cursor_icon(CursorIcon::Grab);
            }

            self.takes_a_press(ui, bench, stage, (&laid, &drawn), (&pointed, at));

            if drawn.contains_pointer() && self.held.is_none() {
                self.zooms(ui, scale, whole_of(sheet.lasts), at.x);
            }
        }

        if let Some(Held::Pans) = self.held {
            let by = ui.input(|input| input.pointer.delta().y);

            ui.set_cursor_icon(CursorIcon::Grabbing);
            ui.scroll_with_delta(vec2(0.0, by));
        }

        menus(ui, bench, stage, (&laid, &drawn), &pointed);
        self.steps(ui, bench, &stop, &laid);
        aloud::ring(ui, &stop, shown_in.intersect(drawn_in));

        let said = match &pointed {
            Under::Key(row, at) => Some(said_of_keys(sheet, &row.whose, *at)),
            Under::Mark(_, mark) => Some(said_of_a_mark(mark)),
            Under::Row(row) if row.is_gone => Some(
                match row.whose {
                    Whose::Piece(_) => "The figure has no such piece",
                    Whose::Shape(_) => "The model has no such shape",
                    Whose::All | Whose::Joint(_) => "The model has no such joint",
                }
                .to_owned(),
            ),
            Under::Row(_) | Under::Marks | Under::Nothing => None,
        };

        if let Some(said) = said.filter(|_| !drawn.dragged()) {
            drawn.on_hover_text_at_pointer(said);
        }
    }

    fn takes_a_press(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        stage: &Stage,
        (laid, drawn): (&Laid<'_>, &Response),
        (pointed, at): (&Under<'_>, Pos2),
    ) {
        let pressed = ui.input(|input| input.pointer.primary_pressed());
        let seconds = laid.scale.seconds(at.x);

        if drawn.double_clicked() {
            self.held = None;

            match pointed {
                Under::Row(Row {
                    whose: whose @ (Whose::Joint(_) | Whose::Piece(_) | Whose::Shape(_)),
                    is_gone: false,
                    ..
                }) => {
                    let to = self.settled(ui, (laid.sheet, None), (seconds, laid.scale), None);

                    bench.clipping.stands_on(whose);
                    sets_keys(bench, stage, to.clamp(0.0, laid.sheet.lasts));
                }

                Under::Row(_) | Under::Marks | Under::Nothing => self.across = None,
                Under::Key(..) | Under::Mark(..) => {}
            }

            return;
        }

        if !pressed || !drawn.is_pointer_button_down_on() {
            return;
        }

        self.held = Some(match pointed {
            Under::Key(row, at) => {
                bench.chooses_keys(row.whose.clone(), *at);

                Held::Keys {
                    whose: row.whose.clone(),
                    at: thousandths(*at),
                    from: seconds,
                }
            }

            Under::Mark(mark, held) => {
                bench.clipping.chosen = Some(Chosen::Mark(*mark));

                Held::Mark {
                    mark: *mark,
                    stood: held.seconds,
                    from: seconds,
                }
            }

            Under::Row(_) | Under::Marks | Under::Nothing => Held::Pans,
        });
    }
}

fn chooses_a_row(bench: &mut Bench, laid: &Laid<'_>, at: f32) {
    let row = laid
        .rows
        .iter()
        .enumerate()
        .find(|(row, _)| laid.of_a_row(*row).y_range().contains(at));

    if let Some((_, row)) = row {
        bench.clipping.chosen = None;
        bench.clipping.stands_on_nothing();

        if !row.is_gone {
            bench.clipping.stands_on(&row.whose);
        }
    }
}

fn menus(
    ui: &Ui,
    bench: &mut Bench,
    stage: &Stage,
    (laid, drawn): (&Laid<'_>, &Response),
    pointed: &Under<'_>,
) {
    let kept = ui.scope_id().with("menu of");

    if ui.input(|input| input.pointer.button_pressed(PointerButton::Secondary))
        && drawn.contains_pointer()
        && let Some(at) = ui.input(|input| input.pointer.interact_pos())
    {
        let menu = match pointed {
            Under::Key(row, at) => {
                bench.chooses_keys(row.whose.clone(), *at);

                Menu::OfKeys(row.whose.clone(), thousandths(*at))
            }

            Under::Mark(mark, _) => {
                bench.clipping.chosen = Some(Chosen::Mark(*mark));

                Menu::OfAMark
            }

            Under::Row(row) => {
                bench.clipping.stands_on(&row.whose);

                Menu::ToSet(laid.scale.seconds(at.x).clamp(0.0, laid.sheet.lasts))
            }

            Under::Marks | Under::Nothing => {
                Menu::ToSet(laid.scale.seconds(at.x).clamp(0.0, laid.sheet.lasts))
            }
        };

        ui.data_mut(|data| data.insert_temp(kept, menu));
    }

    drawn.context_menu(|ui| {
        ui.set_min_width(150.0);

        match ui.data(|data| data.get_temp::<Menu>(kept)) {
            Some(Menu::OfKeys(whose, at)) => keys_menu(ui, bench, laid.sheet, (&whose, at)),

            Some(Menu::OfAMark) => {
                if ui
                    .add(egui::Button::new("Remove mark").shortcut_text("Del"))
                    .clicked()
                {
                    bench.removes_the_chosen_key();
                }
            }

            Some(Menu::ToSet(at)) => {
                let is_of_one = bench.clipping.whose_keys_are_set().is_some();

                if ui
                    .add_enabled(is_of_one, egui::Button::new("Set a key here"))
                    .clicked()
                {
                    sets_keys(bench, stage, at);
                }
            }

            None => {}
        }
    });
}

fn keys_menu(ui: &mut Ui, bench: &mut Bench, sheet: &Sheet, (whose, at): (&Whose, u32)) {
    let Some(clip) = &sheet.clip else {
        return;
    };
    let goes = moment_of(clip, whose, at);

    let ways = goes
        .filter(|_| !matches!(whose, Whose::Piece(_)))
        .map(Onward::ways);

    for way in ways.into_iter().flatten() {
        if ui
            .selectable_label(goes == Some(way), said_of_a_way(way))
            .clicked()
        {
            bench.changes_the_clip(EASES_KEYS, |clip| eases_keys(clip, whose, at, way));
        }
    }

    if ways.is_some() {
        if ui.button(SMOOTHS).clicked() {
            bench.smooths_the_chosen_key();
        }

        ui.separator();
    }

    if ui
        .add(egui::Button::new("Copy").shortcut_text("Ctrl+C"))
        .clicked()
        && let Some(copied) = copied_from(clip, whose, at)
    {
        ui.ctx().copy_text(copied.written());
    }

    if ui
        .add(egui::Button::new("Remove").shortcut_text("Del"))
        .clicked()
    {
        bench.removes_the_chosen_key();
    }
}

fn labelled(
    ui: &Ui,
    (within, named): (Rect, &Response),
    (said, depth): (&str, u16),
    (is_chosen, colour): (bool, Color32),
) {
    let is_pointed = named.hover_pos().is_some_and(|at| within.contains(at));

    if is_chosen {
        ui.painter().rect_filled(within, 0.0, look::CHOSEN);
    } else if is_pointed {
        ui.painter().rect_filled(within, 0.0, look::RAISED);
    }

    let indent = f32::from(depth.min(MOST_INDENTED)) * INDENT;
    let words = within
        .with_min_x(within.left() + look::PAD + indent)
        .with_max_x(within.right() - look::SMALL);
    let is_cut_short = look::name(ui, words, said, colour);

    if is_cut_short && is_pointed {
        named.clone().on_hover_text(said);
    }
}

fn painted(
    ui: &Ui,
    bench: &Bench,
    laid: &Laid<'_>,
    (said_in, named): (Rect, &Response),
    pointed: &Under<'_>,
) {
    let beside = |lane: Rect| Rect::from_x_y_ranges(said_in.x_range(), lane.y_range());
    let marks = laid.of_the_marks();

    labelled(ui, (beside(marks), named), (MARKS, 0), (false, look::QUIET));
    look::rule_under(ui, marks.with_min_x(said_in.left()));

    for (at, mark) in laid.marks().iter().enumerate() {
        flagged(
            ui,
            (marks, laid.scale),
            mark,
            (
                bench.clipping.chosen == Some(Chosen::Mark(at)),
                matches!(pointed, Under::Mark(under, _) if *under == at),
            ),
        );
    }

    for (at, row) in laid.rows.iter().enumerate() {
        let lane = laid.of_a_row(at);

        if !ui.is_rect_visible(lane) {
            continue;
        }

        let is_chosen = bench.clipping.is_stood_on(&row.whose);
        let colour = match (row.is_gone, is_chosen, &row.whose) {
            (true, ..) => look::WARNING,
            (_, true, _) | (_, _, Whose::All) => look::TEXT,
            _ => look::QUIET,
        };

        labelled(
            ui,
            (beside(lane), named),
            (&row.named, row.depth),
            (is_chosen, colour),
        );
        keyed(ui, bench, (row, lane), laid.scale, pointed);
        look::rule_under(ui, lane.with_min_x(said_in.left()));
    }

    ui.painter().vline(
        laid.drawn_in.left(),
        laid.drawn_in.y_range(),
        look::hairline(ui.ctx(), look::UNDER_ALL),
    );
}

fn keyed(ui: &Ui, bench: &Bench, (row, lane): (&Row, Rect), scale: Scale, pointed: &Under<'_>) {
    let paint = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));

    if let (Some(first), Some(last)) = (row.moments.first(), row.moments.last()) {
        paint.hline(
            scale.at(*first).max(lane.left())..=scale.at(*last).min(lane.right()),
            lane.center().y,
            look::hairline(ui.ctx(), look::BORDER),
        );
    }

    for at in &row.moments {
        let is_chosen = matches!(
            &bench.clipping.chosen,
            Some(Chosen::Keys { whose, at: chosen })
                if *chosen == thousandths(*at) && (*whose == row.whose || *whose == Whose::All)
        );
        let is_pointed = matches!(
            pointed,
            Under::Key(under, moment) if under.whose == row.whose && moment == at
        );

        diamond(
            &paint,
            lane,
            pos2(scale.at(*at), lane.center().y),
            (is_chosen, is_pointed),
        );
    }
}

fn flagged(
    ui: &Ui,
    (lane, scale): (Rect, Scale),
    mark: &MarkOfAClip,
    (is_chosen, is_pointed): (bool, bool),
) {
    let paint = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
    let from = scale.at(mark.seconds);
    let colour = match (is_chosen, is_pointed) {
        (true, _) => look::ACCENT,
        (false, true) => look::BRIGHT,
        (false, false) => look::QUIET,
    };

    if mark.lasts > 0.0 {
        paint.rect_filled(
            Rect::from_x_y_ranges(
                from..=scale.at(mark.seconds + mark.lasts),
                lane.bottom() - look::RULE * 2.0..=lane.bottom(),
            ),
            0.0,
            colour,
        );
    }

    paint.vline(from, lane.y_range(), look::hairline(ui.ctx(), colour));
    paint.add(Shape::convex_polygon(
        vec![
            pos2(from, lane.top() + look::RULE),
            pos2(from + look::PAD, lane.top() + look::SMALL + look::RULE),
            pos2(from, lane.top() + look::PAD + look::RULE),
        ],
        colour,
        Stroke::NONE,
    ));

    let words = lane
        .with_min_x(from + look::PAD + look::SMALL)
        .intersect(lane);

    if from >= lane.left() && words.width() >= NARROWEST_NAMED {
        look::said_in(
            ui,
            words,
            &mark.tells,
            look::QUIET,
            FontId::proportional(look::SMALL_TYPE),
        );
    }
}
