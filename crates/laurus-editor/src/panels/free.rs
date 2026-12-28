use std::collections::{BTreeMap, BTreeSet};

use egui::{
    Align, Button, ComboBox, Frame, Key, Label, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Spinner, TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use laurus_fetch::{Asked, Coding, Error, Form, Giver, Kind, LICENCE, Offer};

use super::files::{Tile, size_of_a_tile, tile, tile_across};
use crate::{
    bench::Bench,
    dragging::Load,
    fetching::{Known, Told, Turn, any_here, file_of},
    files::{Found, Kind as OfAFile},
    glyph::Icon,
    look::{self, Marked},
    pictured::Look,
};

pub const ASKS: &str = "Search the library";
pub const FETCHES: &str = "Fetch";
pub const PLACES: &str = "Place in the view";
pub const SETS_THE_SKY: &str = "Set as the sky";
pub const STOPS: &str = "Stop";
pub const SHOWS_MORE: &str = "Show more";
pub const TRIES_AGAIN: &str = "Try again";

const ROOM_FOR_ONE_HEAD: f32 = 640.0;
const ROOM_FOR_DETAILS_BESIDE: f32 = 520.0;
const DETAILS_WIDE: f32 = 264.0;
const DETAILS_HIGH: f32 = 160.0;
const SEARCH_WIDTH: f32 = 212.0;
const MOST_PICTURES_KEPT_FOR_ANOTHER_SEARCH: usize = 512;
const LEAST_MEGABYTES_SAID: f64 = 0.1;
const A_TILE: f32 = 96.0;
const WANTED_AT_FIRST: (Coding, u32) = (Coding::Jpg, 2);
const WANTED_OF_A_SKY_AT_FIRST: (Coding, u32) = (Coding::Hdr, 4);

enum Seen {
    Coming,
    Shown(TextureHandle),
    Not,
}

enum Sizes {
    Coming,
    Here(Vec<Form>),
    Not(Error),
}

struct Coming {
    turn: Turn,
    from: usize,
}

pub struct Free {
    giver: Giver,
    kind: Kind,
    words: String,
    asked: Option<Asked>,
    coming: Option<Coming>,
    offers: Vec<Offer>,
    all: usize,
    next: Option<usize>,
    why_not: Option<Error>,
    pictures: BTreeMap<Known, Seen>,
    chosen: Option<Offer>,
    sizes: Option<Sizes>,
    wanted: (Coding, u32),
    wanted_of_a_sky: (Coding, u32),
    here: BTreeSet<String>,
    here_as_of: Option<u64>,
}

impl Default for Free {
    fn default() -> Self {
        Self {
            giver: Giver::PolyHaven,
            kind: Kind::Model,
            words: String::new(),
            asked: None,
            coming: None,
            offers: Vec::new(),
            all: 0,
            next: None,
            why_not: None,
            pictures: BTreeMap::new(),
            chosen: None,
            sizes: None,
            wanted: WANTED_AT_FIRST,
            wanted_of_a_sky: WANTED_OF_A_SKY_AT_FIRST,
            here: BTreeSet::new(),
            here_as_of: None,
        }
    }
}

const fn several(kind: Kind) -> &'static str {
    match kind {
        Kind::Model => "models",
        Kind::Material => "materials",
        Kind::Sky => "skies",
    }
}

const fn glyph_of(kind: Kind) -> Icon {
    match kind {
        Kind::Model => Icon::Model,
        Kind::Material => Icon::Picture,
        Kind::Sky => OfAFile::Sky.glyph(),
    }
}

const fn puts(kind: Kind) -> &'static str {
    match kind {
        Kind::Model | Kind::Material => PLACES,
        Kind::Sky => SETS_THE_SKY,
    }
}

const fn puts_what_is_here(kind: Kind) -> &'static str {
    match kind {
        Kind::Model | Kind::Material => "double-click or drag into the viewport to place",
        Kind::Sky => "double-click or drag into the viewport to set it as the sky",
    }
}

fn credited(offer: &Offer) -> String {
    let named = offer.giver.named();

    if offer.by == named {
        format!("From {named}")
    } else {
        format!("By {}, from {named}", offer.by)
    }
}

fn line(ui: &mut Ui, said: impl Into<RichText>) {
    ui.add(Label::new(said.into()).wrap());
}

fn within_a_frame<Shown>(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    Frame::new()
        .inner_margin(Margin::same(look::PAD as i8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = look::SMALL;
            shows(ui)
        })
        .inner
}

fn turning(ui: &mut Ui, said: &str) {
    ui.horizontal(|ui| {
        ui.add(Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(Label::new(RichText::new(said).color(look::QUIET)).truncate());
    });
}

pub fn sized(bytes: u64) -> String {
    let megabytes = (bytes as f64 / f64::from(1 << 20)).max(LEAST_MEGABYTES_SAID);

    if megabytes >= 1024.0 {
        format!("{:.1} GB", megabytes / 1024.0)
    } else if megabytes < 10.0 {
        format!("{megabytes:.1} MB")
    } else {
        format!("{megabytes:.0} MB")
    }
}

fn nearest(forms: &[Form], kind: Kind, (coding, thousands): (Coding, u32)) -> Option<&Form> {
    forms.iter().min_by_key(|form| {
        let is_coded_otherwise = form.coding != coding;

        (
            is_coded_otherwise && kind != Kind::Sky,
            form.thousands > thousands,
            form.thousands.abs_diff(thousands),
            is_coded_otherwise,
        )
    })
}

fn as_it_is_put(kind: Kind, file: &str) -> Found {
    Found {
        kind: match kind {
            Kind::Model | Kind::Material => OfAFile::Model,
            Kind::Sky => OfAFile::Sky,
        },
        file: file.to_owned(),
    }
}

fn why(ui: &mut Ui, giver: Giver, error: &Error) -> bool {
    let (said, tone) = if error.is_out_of_reach() {
        (
            format!("{} cannot be reached from here", giver.named()),
            look::WARNING,
        )
    } else {
        (
            format!("{} did not give what was asked for", giver.named()),
            look::WRONG,
        )
    };

    line(ui, RichText::new(said).color(tone));
    line(ui, RichText::new(error.to_string()).color(look::DIM));

    ui.add(Button::new(TRIES_AGAIN)).clicked()
}

impl Free {
    pub fn is_waiting(&self) -> bool {
        self.coming.is_some()
            || matches!(self.sizes, Some(Sizes::Coming))
            || self
                .pictures
                .values()
                .any(|seen| matches!(seen, Seen::Coming))
    }

    fn forgets_what_came(&mut self) {
        self.asked = None;
        self.coming = None;
        self.offers.clear();
        self.all = 0;
        self.next = None;
        self.why_not = None;
        self.chosen = None;
        self.sizes = None;
    }

    fn asks(&mut self, bench: &mut Bench, asked: Asked) {
        let begun = bench.fetching.looks_for(self.giver, asked.clone());

        self.why_not = None;
        self.pictures
            .retain(|_, seen| !matches!(seen, Seen::Coming));

        if matches!(self.sizes, Some(Sizes::Coming)) {
            self.chosen = None;
            self.sizes = None;
        }

        self.coming = bench.tried(begun).map(|turn| Coming {
            turn,
            from: asked.from,
        });
        self.asked = Some(asked);
    }

    fn asks_anew(&mut self, bench: &mut Bench) {
        self.forgets_what_came();

        if self.pictures.len() > MOST_PICTURES_KEPT_FOR_ANOTHER_SEARCH {
            self.pictures.clear();
        }

        self.asks(
            bench,
            Asked {
                kind: self.kind,
                words: self.words.trim().to_owned(),
                from: 0,
            },
        );
    }

    fn asks_for_more(&mut self, bench: &mut Bench, from: usize) {
        if let Some(asked) = self.asked.clone() {
            self.asks(bench, Asked { from, ..asked });
        }
    }

    fn hears(&mut self, ui: &Ui, bench: &Bench) {
        let Some(looker) = bench.fetching.looker() else {
            return;
        };

        for told in looker.hears() {
            match told {
                Told::Offers { turn, page } => {
                    let Some(coming) = self.coming.take_if(|coming| coming.turn == turn) else {
                        continue;
                    };

                    match page {
                        Ok(page) => {
                            let known: BTreeSet<Known> =
                                self.offers.iter().map(Known::from).collect();

                            self.offers.extend(
                                page.offers
                                    .into_iter()
                                    .filter(|offer| !known.contains(&Known::from(offer))),
                            );
                            self.all = page.all;
                            self.next = page.next.filter(|next| *next > coming.from);
                        }

                        Err(error) => self.why_not = Some(error),
                    }
                }

                Told::Forms { of, forms } => {
                    let is_chosen = self
                        .chosen
                        .as_ref()
                        .is_some_and(|chosen| Known::from(chosen) == of);

                    if is_chosen {
                        self.sizes = Some(match forms {
                            Ok(forms) => Sizes::Here(forms),
                            Err(error) => Sizes::Not(error),
                        });
                    }
                }

                Told::Picture { of, image } => {
                    let seen = image.map_or(Seen::Not, |image| {
                        Seen::Shown(ui.ctx().load_texture(
                            format!("{} {}", of.giver.word(), of.id),
                            image,
                            TextureOptions::LINEAR,
                        ))
                    });

                    self.pictures.insert(of, seen);
                }

                Told::PictureGivenUp { of } => {
                    self.pictures.remove(&of);
                }
            }
        }
    }

    fn looks_what_is_here(&mut self, bench: &Bench) {
        let revision = bench.files.revision();

        if self.here_as_of != Some(revision) {
            self.here = bench
                .files
                .of(OfAFile::Model)
                .chain(bench.files.of(OfAFile::Sky))
                .map(|found| found.file.clone())
                .collect();
            self.here_as_of = Some(revision);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) -> Option<Found> {
        self.hears(ui, bench);
        self.looks_what_is_here(bench);

        ui.spacing_mut().item_spacing.y = 0.0;

        let mut searches = false;

        if ui.available_width() >= ROOM_FOR_ONE_HEAD {
            look::head(ui, |ui| {
                self.choices(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    searches = self.search(ui, SEARCH_WIDTH);
                    self.counted(ui);
                });
            });
        } else {
            look::head(ui, |ui| self.choices(ui));
            look::head(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let room = ui.available_width() - look::CONTROL - look::GAP;

                    searches = self.search(ui, room.max(0.0));
                });
            });
        }

        look::rule(ui);

        if searches {
            self.asks_anew(bench);
        }

        if self.offers.is_empty() {
            self.says_why_nothing_is_shown(ui, bench);

            return None;
        }

        let room = ui.available_rect_before_wrap();

        let Some(chosen) = self.chosen.clone() else {
            self.tiles_within(ui, room, bench);

            return None;
        };
        let (tiles, details) = if room.width() >= ROOM_FOR_DETAILS_BESIDE {
            room.split_left_right_at_x(room.right() - DETAILS_WIDE)
        } else {
            room.split_top_bottom_at_y(room.bottom() - DETAILS_HIGH.min(room.height() * 0.6))
        };

        let placed = self.tiles_within(ui, tiles, bench);

        ui.painter().line_segment(
            if room.width() >= ROOM_FOR_DETAILS_BESIDE {
                [details.left_top(), details.left_bottom()]
            } else {
                [details.left_top(), details.right_top()]
            },
            look::hairline(ui.ctx(), look::LINE),
        );

        let asked_for = ui
            .scope_builder(UiBuilder::new().max_rect(details), |ui| {
                ui.set_clip_rect(details.intersect(ui.clip_rect()));

                ScrollArea::vertical()
                    .id_salt("details")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        within_a_frame(ui, |ui| self.details(ui, bench, &chosen))
                    })
                    .inner
            })
            .inner;

        placed.or(asked_for)
    }

    fn choices(&mut self, ui: &mut Ui) {
        let before = (self.giver, self.kind);

        ui.spacing_mut().item_spacing.x = look::TIGHT;

        look::segments(ui, |ui| {
            for giver in Giver::ALL {
                look::choice(ui, &mut self.giver, giver, giver.named());
            }
        });

        ui.add_space(look::SMALL);

        let gives = self.giver.gives();

        if !gives.contains(&self.kind) {
            self.kind = gives[0];
        }

        look::segments(ui, |ui| {
            for kind in gives {
                look::choice(
                    ui,
                    &mut self.kind,
                    *kind,
                    look::spoken(several(*kind)).as_str(),
                );
            }
        });

        ui.spacing_mut().item_spacing.x = look::GAP;

        if before != (self.giver, self.kind) {
            self.forgets_what_came();
        }
    }

    fn search(&mut self, ui: &mut Ui, wide: f32) -> bool {
        let is_clicked = look::icon_button(ui, Icon::Search, ASKS)
            .on_hover_text(format!("Ask {} now", self.giver.named()))
            .clicked();
        let field = look::search(ui, &mut self.words, wide);

        is_clicked || field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
    }

    fn counted(&self, ui: &mut Ui) {
        if !self.offers.is_empty() {
            let said = format!("{} of {}", self.offers.len(), self.all);

            ui.label(RichText::new(said).color(look::DIM));
        }
    }

    fn says_why_nothing_is_shown(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let named = self.giver.named();
        let kinds = several(self.kind);

        if self.coming.is_some() || self.why_not.is_some() {
            let tries_again = within_a_frame(ui, |ui| {
                if let Some(error) = self.why_not.as_ref().filter(|_| self.coming.is_none()) {
                    return why(ui, self.giver, error);
                }

                turning(ui, &format!("Asking {named} for {kinds}…"));
                false
            });

            if tries_again {
                self.asks_for_more(bench, 0);
            }

            return;
        }

        match &self.asked {
            Some(Asked { words, .. }) if words.is_empty() => look::nothing(
                ui,
                Icon::Search,
                &format!("{named} has no {kinds} to show"),
                "",
            ),

            Some(Asked { words, .. }) => look::nothing(
                ui,
                Icon::Search,
                &format!("None of {named}'s {kinds} match “{words}”"),
                "Try another word for it, or fewer",
            ),

            None => {
                let title = format!("{named} gives its {kinds} away under {LICENCE}");
                let description = format!(
                    "Search for something, or see what is fetched most. {named} is not asked before that."
                );

                let told = look::Blank {
                    icon: Some(glyph_of(self.kind)),
                    title: &title,
                    line: &description,
                };

                let asks = look::blank(ui, told, |ui| ui.button(format!("Ask {named}")).clicked());

                if asks {
                    self.asks_anew(bench);
                }
            }
        }
    }

    fn tiles_within(&mut self, ui: &mut Ui, rect: Rect, bench: &mut Bench) -> Option<Found> {
        let mut to_place = None;

        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));

            ScrollArea::vertical()
                .id_salt("offers")
                .auto_shrink(false)
                .show(ui, |ui| {
                    to_place = self.tiles(ui, bench);
                    self.what_comes_after(ui, bench);
                });
        });

        to_place
    }

    fn tiles(&mut self, ui: &mut Ui, bench: &Bench) -> Option<Found> {
        let (columns, across) = tile_across(ui.available_width() - 2.0 * look::PAD, A_TILE);
        let size = size_of_a_tile(across);
        let pitch = size + vec2(look::GAP, look::GAP);
        let rows = self.offers.len().div_ceil(columns);

        let (all, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), rows as f32 * pitch.y),
            Sense::hover(),
        );
        let mut to_place = None;
        let mut chosen = None;

        for (at, offer) in self.offers.iter().enumerate() {
            let (row, column) = (at / columns, at % columns);

            let rect = Rect::from_min_size(
                pos2(
                    all.left() + look::PAD + column as f32 * pitch.x,
                    all.top() + row as f32 * pitch.y,
                ),
                size,
            );

            if !ui.is_rect_visible(rect) {
                continue;
            }

            let known = Known::from(offer);
            let seen_as = match self.pictures.get(&known) {
                Some(Seen::Shown(texture)) => Look::Picture {
                    texture: texture.id(),
                    size: texture.resolution_vec2(),
                },

                Some(Seen::Coming | Seen::Not) => Look::Icon,

                None => {
                    if let Some(looker) = bench.fetching.looker() {
                        looker.wants_the_picture_of(offer);
                        self.pictures.insert(known.clone(), Seen::Coming);
                    }

                    Look::Icon
                }
            };

            let here = any_here(&self.here, offer);
            let is_chosen = self.chosen.as_ref() == Some(offer);

            let response = ui.interact(
                rect,
                ui.make_persistent_id(("free", offer.giver.word(), &offer.id)),
                Sense::click_and_drag(),
            );

            look::named(
                ui,
                &response,
                &if here.is_some() {
                    format!("{}, fetched", offer.name)
                } else {
                    offer.name.clone()
                },
            );
            tile(
                ui,
                &response,
                &Tile {
                    is_dim: false,
                    icon: glyph_of(offer.kind),
                    name: &offer.name,
                    marked: if is_chosen {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    },
                    seen_as,
                    fills: false,
                },
            );

            if response.clicked() {
                chosen = Some(offer.clone());
            }

            let Some(file) = here else {
                response.on_hover_text(format!("{}\n{}", offer.name, credited(offer)));

                continue;
            };
            let mark = rect.right_top() + vec2(-look::ICON, look::ICON);

            ui.painter()
                .circle_filled(mark, look::ICON * 0.5, look::PANEL);
            Icon::Check.paint(ui.painter(), mark, look::SUCCESS);
            response.dnd_set_drag_payload(Load::File(as_it_is_put(offer.kind, file)));

            if response.double_clicked() {
                to_place = Some(as_it_is_put(offer.kind, file));
            }

            response.on_hover_text(format!(
                "{}\n{}\nIn the project: {}",
                offer.name,
                credited(offer),
                puts_what_is_here(offer.kind)
            ));
        }

        if let Some(offer) = chosen {
            self.chooses(offer, bench);
        }

        to_place
    }

    fn chooses(&mut self, offer: Offer, bench: &Bench) {
        if self.chosen.as_ref() == Some(&offer) {
            return;
        }

        if let Some(looker) = bench.fetching.looker() {
            looker.wants_the_forms_of(&offer);
        }

        self.sizes = Some(Sizes::Coming);
        self.chosen = Some(offer);
    }

    fn what_comes_after(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let Some(next) = self.next else {
            return;
        };

        let asks = within_a_frame(ui, |ui| {
            if self.coming.is_some() {
                turning(ui, &format!("Asking {} for more…", self.giver.named()));

                false
            } else if let Some(error) = &self.why_not {
                why(ui, self.giver, error)
            } else {
                ui.add(Button::new(SHOWS_MORE)).clicked()
            }
        });

        if asks {
            self.asks_for_more(bench, next);
        }
    }

    fn details(&mut self, ui: &mut Ui, bench: &mut Bench, offer: &Offer) -> Option<Found> {
        line(ui, look::title(&offer.name));

        let to_place = self.offers_it(ui, bench, offer);

        line(
            ui,
            RichText::new(format!("{}, under {LICENCE}", credited(offer))).color(look::QUIET),
        );

        if offer.kind == Kind::Material
            && let Some([across, along]) = offer.metres
        {
            line(
                ui,
                RichText::new(format!("Covers {across:.1} × {along:.1} m")).color(look::DIM),
            );
        }

        to_place
    }

    fn offers_it(&mut self, ui: &mut Ui, bench: &mut Bench, offer: &Offer) -> Option<Found> {
        let forms = match &self.sizes {
            Some(Sizes::Here(forms)) => forms,

            Some(Sizes::Not(error)) => {
                if why(ui, offer.giver, error) {
                    self.chosen = None;
                    self.chooses(offer.clone(), bench);
                }

                return None;
            }

            Some(Sizes::Coming) | None => {
                turning(ui, "Asking for its sizes…");

                return None;
            }
        };
        let mut wanted = match offer.kind {
            Kind::Model | Kind::Material => self.wanted,
            Kind::Sky => self.wanted_of_a_sky,
        };

        let form = nearest(forms, offer.kind, wanted)?;

        ui.horizontal(|ui| {
            ui.label(RichText::new("Size").color(look::QUIET));

            let response = ComboBox::from_id_salt("form")
                .icon(look::chevron)
                .selected_text(format!("{}, {}", form.named(), sized(form.bytes)))
                .show_ui(ui, |ui| {
                    for form in forms {
                        look::choice(
                            ui,
                            &mut wanted,
                            (form.coding, form.thousands),
                            format!("{}, {}", form.named(), sized(form.bytes)),
                        );
                    }
                })
                .response;

            look::named(ui, &response, "Size of its pictures");
        });

        let known = Known::from(offer);
        let file = file_of(offer, form);
        let mut to_place = None;

        if let Some(fetch) = bench.fetching.going(&known, &form.word()) {
            let is_its_turn = bench
                .fetching
                .first()
                .is_some_and(|first| std::ptr::eq(first, fetch));
            let said = match (fetch.is_stopping(), is_its_turn) {
                (true, _) => "Stopping…".to_owned(),
                (false, true) => format!("Fetching {:.0}%", fetch.share() * 100.0),
                (false, false) => "Waits for another".to_owned(),
            };
            let (track, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), look::SMALL), Sense::hover());

            look::share(ui, track, fetch.share());
            ui.horizontal(|ui| {
                ui.label(RichText::new(said).color(look::QUIET));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(!fetch.is_stopping(), Button::new(STOPS))
                        .clicked()
                    {
                        fetch.stops();
                    }
                });
            });
        } else if self.here.contains(&file) {
            if look::primary(ui, true, Button::new(puts(offer.kind))).clicked() {
                to_place = Some(as_it_is_put(offer.kind, &file));
            }

            line(
                ui,
                RichText::new(format!("In the project as {file}")).color(look::DIM),
            );
        } else if let Some(project) = &bench.project {
            let folder = project.folder.clone();

            if look::primary(ui, true, Button::new(FETCHES)).clicked() {
                let begun =
                    bench
                        .fetching
                        .fetches((offer, form), folder, bench.folders.settings.clone());

                bench.tried(begun);
            }
        } else {
            line(
                ui,
                RichText::new("Open a project to fetch it into").color(look::DIM),
            );
        }

        match offer.kind {
            Kind::Model | Kind::Material => self.wanted = wanted,
            Kind::Sky => self.wanted_of_a_sky = wanted,
        }

        to_place
    }
}
