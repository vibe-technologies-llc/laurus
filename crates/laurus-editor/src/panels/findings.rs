use std::path::Path;

use egui::{Align, Color32, Layout, Rect, RichText, Role, ScrollArea, Sense, Ui, vec2};
use laurus_runtime::{Finding, Found, Namer, Where};

use crate::{
    aloud::{self, End, Laid, Shown, Thing},
    bench::{Ask, Bench},
    deleting::{Deleting, NamedBy},
    files::Kind,
    glyph::Icon,
    log::with_its_causes,
    look::{self, Marked},
};

pub const CHECKS_AGAIN: &str = "Check again";
pub const SHOWS_ALL: &str = "Show all findings";
pub const NAMED: &str = "What was found";
const ROOM_FOR_WHERE: f32 = 420.0;
const SHARE_OF_WHERE: f32 = 0.4;
const LOOKING: &str = "Looking the project over…";
const IS_NO_PROOF: &str = "It is not seen where a script puts a name together as it runs";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sort {
    Broken,
    Unused,
    Remarked,
    Larger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Goes {
    ToWhatSaysIt(Where),
    ToTheFile(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    icon: Icon,
    tone: Color32,
    said: String,
    place: String,
    besides: &'static str,
    goes: Goes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MadeOf {
    times_known: u64,
    hidden: [bool; Sort::ALL.len()],
    listing: u64,
    changes: u64,
}

#[derive(Default)]
pub struct Findings {
    hidden: [bool; Sort::ALL.len()],
    counts: [usize; Sort::ALL.len()],
    names: Option<Deleting>,
    rows: Vec<Row>,
    made_of: Option<MadeOf>,
    stands_on: Option<usize>,
    is_pressed: bool,
}

impl Sort {
    const ALL: [Self; 4] = [Self::Broken, Self::Unused, Self::Larger, Self::Remarked];

    const fn of(finding: &Finding) -> Self {
        match finding {
            Finding::NothingNamesIt => Self::Unused,
            Finding::NotKnownUntilCooked
            | Finding::NoEntitySeemsSought { .. }
            | Finding::NoneKnownAs { .. }
            | Finding::ARuleNamesNothing { .. }
            | Finding::ARuleMeansNothing { .. }
            | Finding::KeptInStepWithItsFilm
            | Finding::QuietAllThrough { .. }
            | Finding::DarkerThanReal { .. }
            | Finding::BrighterThanReal { .. }
            | Finding::HalfAMetal { .. } => Self::Remarked,

            Finding::AmissInARule { .. } if !finding.is_broken() => Self::Remarked,
            finding if finding.is_broken() => Self::Broken,
            _ => Self::Larger,
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Broken => "Broken",
            Self::Unused => "Named by nothing",
            Self::Larger => "Larger than need be",
            Self::Remarked => "Worth a look",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Broken => Icon::Failure,
            Self::Unused | Self::Remarked => Icon::Notice,
            Self::Larger => Icon::Gauge,
        }
    }

    const fn tone(self) -> Color32 {
        match self {
            Self::Broken => look::WRONG,
            Self::Unused | Self::Remarked => look::QUIET,
            Self::Larger => look::WARNING,
        }
    }
}

fn said_of(at: &Where) -> String {
    match &at.entity {
        Some(entity) => format!("{at}, {entity}"),
        None => at.to_string(),
    }
}

impl Row {
    fn of(found: &Found) -> Self {
        let sort = Sort::of(&found.is);
        let is_written_here =
            Kind::of(Path::new(&found.at.file)).is_some_and(Kind::is_written_here);

        let says_it_where_it_is = match found.is {
            Finding::DoesNotRead { .. } => is_written_here && found.at.line.is_some(),
            _ => sort == Sort::Broken,
        };

        Self {
            icon: sort.icon(),
            tone: sort.tone(),
            said: if sort == Sort::Unused {
                format!("Nothing names {}", found.at.file)
            } else {
                found.is.to_string()
            },
            place: if sort == Sort::Unused {
                String::new()
            } else {
                said_of(&found.at)
            },
            besides: if sort == Sort::Unused {
                IS_NO_PROOF
            } else {
                ""
            },
            goes: if says_it_where_it_is {
                Goes::ToWhatSaysIt(found.at.clone())
            } else {
                Goes::ToTheFile(found.at.file.clone())
            },
        }
    }

    pub fn of_who_names(namer: &Namer) -> Self {
        Self {
            icon: Kind::of(Path::new(&namer.at.file)).map_or(Icon::List, Kind::glyph),
            tone: look::QUIET,
            said: namer.to_string(),
            place: String::new(),
            besides: "",
            goes: Goes::ToWhatSaysIt(namer.at.clone()),
        }
    }

    fn whole(&self) -> String {
        [self.said.as_str(), &self.place, self.besides]
            .into_iter()
            .filter(|said| !said.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn asks(&self) -> Ask {
        match &self.goes {
            Goes::ToWhatSaysIt(at) => Ask::GoTo(at.clone()),
            Goes::ToTheFile(file) => Ask::Reveal(file.clone()),
        }
    }

    pub fn paints(&self, ui: &Ui, rect: Rect) {
        let within = rect.shrink2(vec2(look::PAD, 0.0));
        let icon = within.left_center() + vec2(look::ICON * 0.5, 0.0);
        let mut said = within.with_min_x(within.left() + look::ICON + look::GAP);

        self.icon.paint(ui.painter(), icon, self.tone);

        if !self.place.is_empty() && rect.width() >= ROOM_FOR_WHERE {
            let place = said.with_min_x(said.right() - said.width() * SHARE_OF_WHERE);

            said.max.x = place.left() - look::GAP;
            look::name(ui, place, &self.place, look::DIM);
        }

        look::name(ui, said, &self.said, look::TEXT);
    }
}

impl Findings {
    pub fn shows_who_names(&mut self, what: Deleting) {
        self.names = Some(what);
        self.is_to_begin_anew();
    }

    pub fn shows_all(&mut self) {
        self.names = None;
        self.hidden = Default::default();
        self.is_to_begin_anew();
    }

    fn is_to_begin_anew(&mut self) {
        self.rows.clear();
        self.made_of = None;
        self.stands_on = None;
    }

    fn follows(&mut self, bench: &Bench) {
        let made_of = MadeOf {
            times_known: bench.checking.times_known(),
            hidden: self.hidden,
            listing: bench.files.revision(),
            changes: bench.versions.times_changed(),
        };

        if self.made_of.as_ref() == Some(&made_of) {
            return;
        }

        let Some(Ok(uses)) = bench.checking.known() else {
            self.rows.clear();
            self.counts = Default::default();

            return;
        };

        self.rows = match &self.names {
            Some(of) => match bench.who_names(of) {
                NamedBy::These(namers) => namers.iter().map(Row::of_who_names).collect(),
                NamedBy::Awaited | NamedBy::NobodyKnows => return,
            },

            None => {
                let mut sorted: Vec<(Sort, &Found)> = uses
                    .found
                    .iter()
                    .map(|found| (Sort::of(&found.is), found))
                    .collect();

                self.counts =
                    Sort::ALL.map(|sort| sorted.iter().filter(|(of, _)| *of == sort).count());
                sorted.retain(|(sort, _)| !self.hidden[*sort as usize]);
                sorted.sort_by_key(|(sort, _)| *sort);
                sorted
                    .into_iter()
                    .map(|(_, found)| Row::of(found))
                    .collect()
            }
        };

        self.stands_on = self.stands_on.filter(|at| *at < self.rows.len());
        self.made_of = Some(made_of);
    }

    fn sorts(&mut self, ui: &mut Ui) {
        look::segments(ui, |ui| {
            for sort in Sort::ALL {
                let hidden = &mut self.hidden[sort as usize];
                let said = self.counts[sort as usize].to_string();
                let does = if *hidden { "Show" } else { "Hide" };

                let response = look::toggle(ui, !*hidden, (sort.icon().atom(), said));

                look::named(ui, &response, sort.title());

                if response
                    .on_hover_text(format!("{does} what is {}", sort.title().to_lowercase()))
                    .clicked()
                {
                    *hidden = !*hidden;
                }
            }
        });
    }

    fn head(&mut self, ui: &mut Ui, bench: &mut Bench) {
        look::head(ui, |ui| {
            let of = self.names.as_ref().map(Deleting::called);

            if of.is_none() {
                self.sorts(ui);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if look::icon_button(ui, Icon::Refresh, CHECKS_AGAIN)
                    .on_hover_text(CHECKS_AGAIN)
                    .clicked()
                {
                    bench.checks_again();
                }

                if of.is_some()
                    && look::icon_button(ui, Icon::Close, SHOWS_ALL)
                        .on_hover_text(SHOWS_ALL)
                        .clicked()
                {
                    self.shows_all();
                }

                if let Some(called) = of {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let said = RichText::new(format!("What names {called}"));

                        ui.add_space(look::PAD);
                        ui.add(egui::Label::new(said).truncate());
                    });
                } else if bench.checking.is_awaited() {
                    look::quiet(ui, "Checking…");
                }
            });
        });

        look::rule(ui);
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        ui.spacing_mut().item_spacing.y = 0.0;

        if bench.document.is_none() {
            look::nothing(
                ui,
                Icon::Check,
                "Nothing is open",
                "What is named and missing in a project is told here once one is",
            );

            return;
        }

        bench.checking.is_looked_at();
        self.follows(bench);
        self.head(ui, bench);

        match bench.checking.known() {
            None => {
                look::nothing(ui, Icon::Check, LOOKING, "");

                return;
            }

            Some(Err(error)) => {
                let said = with_its_causes(error);

                look::nothing(ui, Icon::Failure, "It could not be looked over", &said);

                return;
            }

            Some(Ok(_)) if self.made_of.is_none() => {
                look::nothing(ui, Icon::Check, LOOKING, "");

                return;
            }

            Some(Ok(_)) => {}
        }

        if self.rows.is_empty() {
            let (title, line) = if self.names.is_some() {
                ("Nothing names it", IS_NO_PROOF)
            } else if self.counts.iter().any(|count| *count > 0) {
                (
                    "Nothing of this sort",
                    "Show another sort of what was found",
                )
            } else {
                (
                    "Nothing was found",
                    "All that is named is there and reads, and something names every file",
                )
            };

            look::nothing(ui, Icon::Check, title, line);

            return;
        }

        self.lists(ui, bench);
    }

    fn lists(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let rows = std::mem::take(&mut self.rows);

        ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            look::ROW,
            rows.len(),
            |ui, seen| {
                let first = ui
                    .max_rect()
                    .translate(vec2(0.0, -(seen.start as f32) * look::ROW));
                let laid = Laid {
                    first: first.with_max_y(first.top() + look::ROW),
                    columns: 1,
                    across: 0.0,
                    down: look::ROW,
                };

                self.steps(ui, &rows, (&laid, seen.start), bench);

                for at in seen {
                    let row = &rows[at];
                    let (rect, _) = ui
                        .allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
                    let response =
                        ui.interact(rect, ui.make_persistent_id(("found", at)), Sense::CLICK);
                    let marked = if self.stands_on == Some(at) {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    };

                    look::band(ui, &response, marked);
                    row.paints(ui, rect);

                    if response.clicked() {
                        self.stands_on = Some(at);
                        self.is_pressed = true;
                        bench.asks.push(row.asks());
                    }

                    response.on_hover_text(row.whole());
                }
            },
        );

        self.rows = rows;
    }

    fn steps(&mut self, ui: &Ui, rows: &[Row], (laid, seen): (&Laid, usize), bench: &mut Bench) {
        let within = ui.clip_rect();
        let stop = aloud::stop(ui, within, "findings", NAMED);

        if std::mem::take(&mut self.is_pressed) {
            aloud::is_pressed_into(&stop);
        }

        aloud::ring(ui, &stop, within);

        let told = aloud::things(
            ui,
            &stop,
            self.stands_on.as_ref(),
            aloud::about(rows.len(), self.stands_on, seen).map(|at| Thing {
                of: at,
                shown: Shown::At(laid.at(at).intersect(within)),
                is: Role::Button,
                name: rows[at].whole().replace('\n', ", "),
                is_chosen: self.stands_on == Some(at),
            }),
        );

        aloud::stands_at(ui, &stop, self.stands_on.map(|at| laid.at(at)));

        let pressed = aloud::pressed(ui, &stop);
        let by = pressed.goes.down + pressed.pages * laid.a_page(ui);

        let goes = match pressed.ends_at {
            Some(End::First) => aloud::after(rows.len(), Some(0), 0),
            Some(End::Last) => aloud::after(rows.len(), None, -1),
            None if by != 0 => aloud::after(rows.len(), self.stands_on, by),
            None => None,
        };

        if let Some(to) = told.or(goes) {
            self.stands_on = Some(to);
            ui.scroll_to_rect(laid.at(to), None);
        }

        if pressed.opens
            && let Some(row) = self.stands_on.and_then(|at| rows.get(at))
        {
            bench.asks.push(row.asks());
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_runtime::Finding;

    use super::Sort;

    #[test]
    fn a_remark_is_listed_to_be_looked_at_and_not_as_broken_or_too_large() {
        let remarks = [
            Finding::NotKnownUntilCooked,
            Finding::NoEntitySeemsSought {
                id: "lampp".to_owned(),
            },
            Finding::DarkerThanReal { share: 0.75 },
            Finding::BrighterThanReal { share: 0.8 },
            Finding::HalfAMetal { share: 0.5 },
        ];
        let of_a_table = Finding::NoSuchFileInATable {
            key: "guard".to_owned(),
            file: "gone.glb".to_owned(),
        };

        assert!(
            remarks
                .iter()
                .all(|finding| Sort::of(finding) == Sort::Remarked)
        );
        assert!(Sort::of(&of_a_table) == Sort::Broken);
    }
}
