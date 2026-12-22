use egui::{
    Align, Button, Color32, Layout, Rect, Response, RichText, ScrollArea, Sense, Ui, pos2, vec2,
};
use laurus_render::{Account, Life, Spot, Thing, Told, Touched, Weight, What};

use crate::{
    glyph::Icon,
    look::{self, Marked, ROW},
    panels::costs::milliseconds,
};

const SHARE_OF_THE_LAST_FRAME: f64 = 0.05;
const PART_OF_A_NAME: f32 = 0.3;
const WIDTH_OF_A_PLACE: f32 = 18.0;
const BEFORE_A_NAME: f32 = WIDTH_OF_A_PLACE + look::PAD;
const WIDTH_OF_A_NUMBER: f32 = 64.0;
const WIDTH_OF_A_SIDE: f32 = 44.0;
const SUMMARY_BESIDE_THE_TABS: f32 = 560.0;
const SUMMARY_BESIDE_WHAT_IS_SHOWN: f32 = 800.0;
const BARRIER_BESIDE_A_NAME: f32 = 420.0;
const NARROWEST_MARK: f32 = 2.0;
const LANE: f32 = 1.0;
const WRITTEN: Color32 = look::AXES[2];
pub const SHOWS_THE_WORLD_AGAIN: &str = "Show the world again";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum By {
    #[default]
    Passes,
    Pictures,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Reads,
    Writes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Pass(usize),
    Touched { pass: usize, side: Side, at: usize },
    Dropped(usize),
    Thing(usize),
}

#[derive(Debug, Default)]
pub struct Graph {
    pub is_shown: bool,
    by: By,
    account: Option<Account>,
    seconds: Vec<f64>,
    unfolded: Option<(&'static str, usize)>,
    chosen: Option<Spot>,
}

impl Side {
    const fn word(self) -> &'static str {
        match self {
            Self::Reads => "reads",
            Self::Writes => "writes",
        }
    }

    fn of(self, told: &Told) -> &[Touched] {
        match self {
            Self::Reads => &told.reads,
            Self::Writes => &told.writes,
        }
    }
}

fn shown_by(account: &Account, thing: usize, version: usize) -> Option<Spot> {
    let is_a_picture = matches!(account.things.get(thing)?.what, What::Picture { .. });
    let (pass, write) = account.writer_of(thing, version)?;
    let told = &account.passes[pass];

    (is_a_picture && told.ran()).then(|| told.spot(write.through))
}

pub fn shown_as(account: &Account, word: &str) -> Option<Spot> {
    account
        .ran()
        .flat_map(|(_, told)| &told.writes)
        .filter_map(|write| shown_by(account, write.thing, write.version))
        .find(|spot| spot.to_string() == word)
}

fn first_shown_by(account: &Account, told: &Told) -> Option<Spot> {
    told.writes
        .iter()
        .find_map(|write| shown_by(account, write.thing, write.version))
}

fn last_shown_of(account: &Account, thing: usize) -> Option<Spot> {
    let written = account
        .ran()
        .flat_map(|(_, told)| &told.writes)
        .filter(|write| write.thing == thing)
        .map(|write| write.version)
        .max()?;

    shown_by(account, thing, written)
}

fn runs_the_same_passes(one: &Account, other: &Account) -> bool {
    one.ran()
        .map(|(_, told)| (told.name, told.nth))
        .eq(other.ran().map(|(_, told)| (told.name, told.nth)))
}

fn seconds_of(account: &Account) -> Vec<f64> {
    account
        .ran()
        .map(|(_, told)| told.took().unwrap_or_default().as_secs_f64())
        .collect()
}

impl Graph {
    pub fn peeks_at(&self) -> Option<Spot> {
        self.chosen.filter(|_| self.is_shown)
    }

    pub const fn peeks(&mut self, spot: Spot) {
        self.unfolded = Some((spot.pass, spot.nth));
        self.chosen = Some(spot);
    }

    fn turns_to(&mut self, spot: Option<Spot>) {
        self.chosen = spot.filter(|spot| self.chosen != Some(*spot));
    }

    pub fn hears(&mut self, account: Option<&Account>) {
        let Some(account) = account else {
            if !self.is_shown {
                self.account = None;
            }

            return;
        };

        let last = seconds_of(account);
        let follows = self
            .account
            .as_ref()
            .is_some_and(|had| runs_the_same_passes(had, account));

        if follows {
            for (seconds, last) in self.seconds.iter_mut().zip(last) {
                *seconds += (last - *seconds) * SHARE_OF_THE_LAST_FRAME;
            }
        } else {
            self.seconds = last;
        }

        self.account = Some(account.clone());
    }

    fn rows(&self, account: &Account) -> Vec<Row> {
        match self.by {
            By::Passes => {
                let ran = account.ran().flat_map(|(pass, told)| {
                    let touched = |side: Side| {
                        let many = if self.unfolded == Some((told.name, told.nth)) {
                            side.of(told).len()
                        } else {
                            0
                        };

                        (0..many).map(move |at| Row::Touched { pass, side, at })
                    };

                    [Row::Pass(pass)]
                        .into_iter()
                        .chain(touched(Side::Reads))
                        .chain(touched(Side::Writes))
                });
                let dropped = (0..account.passes.len())
                    .filter(|pass| !account.passes[*pass].ran())
                    .map(Row::Dropped);

                ran.chain(dropped).collect()
            }

            By::Pictures => {
                let mut living: Vec<(usize, usize)> = account
                    .things
                    .iter()
                    .enumerate()
                    .filter_map(|(index, thing)| Some((thing.lives?.first, index)))
                    .collect();

                living.sort_unstable();

                living
                    .into_iter()
                    .map(|(_, index)| Row::Thing(index))
                    .collect()
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.is_shown = true;

        ui.spacing_mut().item_spacing.y = 0.0;

        let Some(account) = self.account.take() else {
            look::nothing(
                ui,
                Icon::States,
                "No frame looked into yet",
                "The passes of a frame and the pictures they write are told here as the view is drawn",
            );
            return;
        };

        self.heading(ui, &account);
        look::rule(ui);

        let rows = self.rows(&account);

        ScrollArea::vertical()
            .id_salt(self.by as u8)
            .auto_shrink(false)
            .show_rows(ui, ROW, rows.len(), |ui, seen| {
                for row in &rows[seen] {
                    self.row(ui, &account, *row);
                }
            });

        self.account = Some(account);
    }

    fn heading(&mut self, ui: &mut Ui, account: &Account) {
        let together = self.seconds.iter().sum::<f64>();
        let dropped = account.dropped().count();
        let living = account
            .things
            .iter()
            .filter(|thing| thing.lives.is_some())
            .count();

        let said = match self.by {
            By::Passes => format!(
                "{} passes in {}, {dropped} dropped",
                account.order.len(),
                milliseconds(together)
            ),
            By::Pictures => format!(
                "{living} pictures and buffers in {}, {} of it shared",
                Weight(account.bytes()),
                Weight(account.bytes_shared())
            ),
        };

        let legend = match self.by {
            By::Passes => "Every pass in the order it ran, and how long the device took",

            By::Pictures => {
                "From the first pass to the last that touches each: blue where it is written, \
                 white where it is read, grey while others lie in its memory"
            }
        };
        let summary = |ui: &mut Ui| {
            ui.label(RichText::new(&said).color(look::QUIET))
                .on_hover_text(legend);
        };
        let is_beside = ui.available_width()
            >= if self.chosen.is_some() {
                SUMMARY_BESIDE_WHAT_IS_SHOWN
            } else {
                SUMMARY_BESIDE_THE_TABS
            };

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            look::segments(ui, |ui| {
                for (by, name) in [(By::Passes, "Passes"), (By::Pictures, "Pictures")] {
                    look::choice(ui, &mut self.by, by, name);
                }
            });

            ui.add_space(look::GAP);
            self.what_is_shown(ui, account);

            if is_beside {
                ui.with_layout(Layout::right_to_left(Align::Center), summary);
            }
        });

        if !is_beside {
            look::head(ui, summary);
        }
    }

    fn what_is_shown(&mut self, ui: &mut Ui, account: &Account) {
        let Some(spot) = self.chosen else {
            return;
        };
        let (colour, told) = match account.written_at(&spot) {
            Some(_) => (
                look::BRIGHT,
                "Seen in the viewport as it was right after its pass",
            ),
            None => (look::WARNING, "No pass of this frame writes it"),
        };

        let button = Button::new((
            RichText::new(spot.to_string()).color(colour),
            Icon::Remove.toned(look::QUIET),
        ));

        let shown = ui
            .scope(|ui| {
                look::lift(ui);
                ui.add(button)
            })
            .inner;

        look::named(ui, &shown, SHOWS_THE_WORLD_AGAIN);

        if shown.on_hover_text(told).clicked() {
            self.chosen = None;
        }
    }

    fn row(&mut self, ui: &mut Ui, account: &Account, row: Row) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());

        match row {
            Row::Pass(pass) => self.pass(ui, account, pass, (rect, response)),
            Row::Dropped(pass) => dropped(ui, account, pass, (rect, response)),

            Row::Thing(thing) => {
                let shows = last_shown_of(account, thing);
                let is_chosen = self.chosen.is_some() && self.chosen == shows;

                if lives(ui, account, (thing, is_chosen), (rect, response)).clicked() {
                    self.turns_to(shows);
                }
            }

            Row::Touched { pass, side, at } => {
                let one = &side.of(&account.passes[pass])[at];
                let shows = shown_by(account, one.thing, one.version);
                let is_chosen = self.chosen.is_some() && self.chosen == shows;

                if touched(ui, account, (side, one, is_chosen), (rect, response)).clicked() {
                    self.turns_to(shows);
                }
            }
        }
    }

    fn pass(
        &mut self,
        ui: &Ui,
        account: &Account,
        pass: usize,
        (rect, response): (Rect, Response),
    ) {
        let told = &account.passes[pass];
        let key = (told.name, told.nth);
        let is_unfolded = self.unfolded == Some(key);
        let at = account.order.iter().position(|ran| *ran == pass);
        let at = at.unwrap_or_default();
        let seconds = self.seconds.get(at).copied().unwrap_or_default();
        let most = self.seconds.iter().copied().fold(f64::EPSILON, f64::max);

        look::named(
            ui,
            &response,
            &format!(
                "{}, {}, {}",
                look::spoken(&told.to_string()),
                milliseconds(seconds),
                if is_unfolded { "unfolded" } else { "folded" }
            ),
        );
        look::band(ui, &response, marked(is_unfolded, false));

        let inside = rect.shrink2(vec2(look::PAD, 0.0));
        let place = part(inside, 0.0, WIDTH_OF_A_PLACE);
        let name = part(
            inside,
            BEFORE_A_NAME,
            (inside.width() * PART_OF_A_NAME).round(),
        );

        let track = Rect::from_min_max(
            name.right_top() + vec2(look::GAP, look::PAD),
            inside.max - vec2(WIDTH_OF_A_NUMBER + look::GAP, look::PAD),
        );

        look::figure(ui, place, &(at + 1).to_string(), look::DIM);
        look::name(ui, name, &look::spoken(&told.to_string()), look::TEXT);
        look::share(ui, track, (seconds / most) as f32);
        look::figure(ui, inside, &milliseconds(seconds), look::TEXT);

        let barriers = told
            .touches()
            .filter(|touched| touched.barrier.is_some())
            .count();
        let response = response.on_hover_text(format!(
            "Reads {} and writes {}, behind {barriers} barriers",
            told.reads.len(),
            told.writes.len()
        ));

        if response.clicked() {
            self.unfolded = (!is_unfolded).then_some(key);
            self.chosen = if is_unfolded {
                None
            } else {
                first_shown_by(account, told)
            };
        }
    }
}

fn part(of: Rect, from: f32, wide: f32) -> Rect {
    Rect::from_min_size(
        of.min + vec2(from, 0.0),
        vec2(wide.min((of.width() - from).max(0.0)), of.height()),
    )
}

const fn marked(is_chosen: bool, is_shown: bool) -> Marked {
    match (is_chosen, is_shown) {
        (_, true) => Marked::Foremost,
        (true, false) => Marked::Chosen,
        (false, false) => Marked::Not,
    }
}

fn dropped(ui: &Ui, account: &Account, pass: usize, (rect, response): (Rect, Response)) {
    let told = &account.passes[pass];
    let why = account
        .dropped()
        .find(|(other, _)| std::ptr::eq(*other, told))
        .map(|(_, why)| account.why(why))
        .unwrap_or_default();
    let inside = rect.shrink2(vec2(look::PAD, 0.0));
    let name = part(
        inside,
        BEFORE_A_NAME,
        (inside.width() * PART_OF_A_NAME).round(),
    );

    let reason = part(
        inside,
        name.right() - inside.left() + look::GAP,
        inside.width(),
    );

    look::named(
        ui,
        &response,
        &format!("{}, dropped: {why}", look::spoken(&told.to_string())),
    );
    look::band(ui, &response, Marked::Not);
    look::name(ui, name, &look::spoken(&told.to_string()), look::DIM);
    look::name(ui, reason, &format!("Dropped: {why}"), look::DIM);

    response.on_hover_text(format!(
        "Not run, since its work reaches neither a reading nor the frame: {why}"
    ));
}

fn touched(
    ui: &Ui,
    account: &Account,
    (side, touched, is_chosen): (Side, &Touched, bool),
    (rect, response): (Rect, Response),
) -> Response {
    let thing = &account.things[touched.thing];
    let name = account.name_of(touched);
    let barrier = touched
        .barrier
        .as_ref()
        .map_or_else(|| "no barrier".to_owned(), ToString::to_string);

    look::named(
        ui,
        &response,
        &format!("{} {name}, {barrier}", look::spoken(side.word())),
    );
    look::band(ui, &response, marked(false, is_chosen));

    let inside = rect.shrink2(vec2(look::PAD, 0.0));
    let indent = BEFORE_A_NAME + look::INDENT;

    let word = part(inside, indent, WIDTH_OF_A_SIDE);
    let rest = part(inside, indent + WIDTH_OF_A_SIDE + look::GAP, inside.width());
    let has_room = rest.width() >= BARRIER_BESIDE_A_NAME;

    let named = part(
        rest,
        0.0,
        if has_room {
            (rest.width() * PART_OF_A_NAME).round()
        } else {
            rest.width()
        },
    );

    look::name(ui, word, side.word(), look::QUIET);
    look::name(ui, named, &name, look::TEXT);

    if has_room {
        look::name(
            ui,
            part(rest, named.width() + look::GAP, rest.width()),
            &barrier,
            look::DIM,
        );
    }

    let upon = if touched.is_built_upon {
        ", upon what is there"
    } else {
        ""
    };

    response.on_hover_text(format!(
        "{name}\n{}\n{} as {}{upon}\n{barrier}",
        thing.what,
        look::spoken(side.word()),
        touched.through
    ))
}

fn span(lane: Rect, life: Life, passes: usize) -> Rect {
    let across = |pass: usize| lane.left() + lane.width() * pass as f32 / passes.max(1) as f32;
    let to = life.last.map_or(passes, |last| last + 1);

    Rect::from_min_max(
        pos2(across(life.first), lane.top()),
        pos2(across(to), lane.bottom()),
    )
}

fn told_of(account: &Account, index: usize, thing: &Thing) -> String {
    let others: Vec<String> = account
        .shares_with(index)
        .map(|other| account.things[other].named.to_string())
        .collect();
    let shares = if others.is_empty() {
        String::new()
    } else {
        format!("\nShares its memory with {}", others.join(", "))
    };

    format!(
        "{}\n{}, {}\nLives {}{shares}",
        thing.named,
        thing.what,
        Weight(thing.bytes.unwrap_or_default()),
        thing.lasts()
    )
}

fn lives(
    ui: &Ui,
    account: &Account,
    (index, is_chosen): (usize, bool),
    (rect, response): (Rect, Response),
) -> Response {
    let thing = &account.things[index];
    let passes = account.order.len();
    let inside = rect.shrink2(vec2(look::PAD, 0.0));
    let name = part(inside, 0.0, (inside.width() * PART_OF_A_NAME).round());

    let lane = Rect::from_min_max(
        name.right_top() + vec2(look::GAP, look::GAP),
        inside.max - vec2(WIDTH_OF_A_NUMBER + look::GAP, look::GAP),
    );

    look::named(
        ui,
        &response,
        &format!(
            "{}, {}",
            thing.named,
            Weight(thing.bytes.unwrap_or_default())
        ),
    );
    look::band(ui, &response, marked(false, is_chosen));
    look::name(ui, name, &thing.named.to_string(), look::TEXT);

    if let Some(bytes) = thing.bytes {
        look::figure(ui, inside, &Weight(bytes).to_string(), look::TEXT);
    }

    if lane.is_positive() {
        let paint = ui.painter();

        paint.rect_filled(lane, LANE, look::INPUT);

        for other in account.shares_with(index) {
            if let Some(life) = account.things[other].lives {
                paint.rect_filled(span(lane, life, passes), LANE, look::RAISED);
            }
        }

        if let Some(life) = thing.lives {
            paint.rect_filled(span(lane, life, passes), LANE, look::BORDER);
        }

        for (at, (_, told)) in account.ran().enumerate() {
            let at = Life {
                first: at,
                last: Some(at),
            };
            let one = span(lane, at, passes);
            let mark = one.with_max_x(one.right().max(one.left() + NARROWEST_MARK));

            for (side, colour) in [(Side::Reads, look::BRIGHT), (Side::Writes, WRITTEN)] {
                if side.of(told).iter().any(|touched| touched.thing == index) {
                    paint.rect_filled(mark.shrink2(vec2(0.0, look::TIGHT)), 0.0, colour);
                }
            }
        }
    }

    response.on_hover_text(told_of(account, index, thing))
}
