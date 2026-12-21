use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use egui::{
    Align2, Atom, AtomExt, Button, Color32, ColorImage, Rect, Response, RichText, ScrollArea,
    Sense, TextStyle, TextWrapMode, TextureHandle, TextureOptions, Ui, UiBuilder, WidgetText,
    epaint::RectShape, pos2, vec2,
};
use laurus_runtime::{Opened, Template};

use crate::{
    bench::{Ask, Bench},
    dialog::ago,
    glyph::Icon,
    look,
    memory::Visit,
    panels::git::how_long_ago,
};

mod album;
pub mod history;

pub use album::Album;
use history::{
    COMMITS_SHOWN, Histories, Kept, NO_COMMITS, NOT_IN_GIT, READING, Standing, UNREADABLE,
};

pub const TEMPLATES: [(Template, &str, &str, Icon); 2] = [
    (
        Template::Empty,
        "Empty",
        "A sky, a view and the plain shapes to build with",
        Icon::Scene,
    ),
    (
        Template::Walk,
        "Walk",
        "A lit ground and a person who walks it",
        Icon::Person,
    ),
];
pub const BEGINS: &str = "Begin a project";
pub const OPENED_BEFORE: &str = "Recent projects";
pub const OPENS_ANOTHER: &str = "Open…";
pub const IS_GONE: &str = "Folder not found";

const WIDEST: f32 = 960.0;
const CARD: f32 = 224.0;
const HISTORY_LINES: usize = 2 + COMMITS_SHOWN;
const LINES_UNDER_THE_PICTURE: f32 = 3.0 + HISTORY_LINES as f32;
const SCENE_FILE: &str = "toml";
const PICTURE_OF_WHAT_IS_GONE: f32 = 0.4;

enum Pictured {
    Nothing,
    Read(ColorImage),
    Shown(TextureHandle),
}

struct Card {
    folder: PathBuf,
    name: String,
    at: Option<SystemTime>,
    is_gone: bool,
    picture: Pictured,
    standing: Option<Standing>,
}

pub struct Hub {
    cards: Vec<Card>,
    histories: Histories,
}

pub fn takes_off(name: &str) -> String {
    format!("Remove {name} from the list")
}

fn named_by_its_folder(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl Card {
    fn of(visit: &Visit, album: &Album, bench: &Bench) -> Option<Self> {
        let folder = &visit.path;
        let is_gone = !folder.exists();
        let is_a_scene = folder
            .extension()
            .is_some_and(|ending| ending == SCENE_FILE);

        if (is_gone && is_a_scene) || (!is_gone && !Opened::is_at(folder)) {
            return None;
        }

        let name = Opened::at(folder)
            .ok()
            .map(|opened| opened.project.name)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| named_by_its_folder(folder));
        let picture = bench
            .tried(album.of(folder))
            .flatten()
            .map_or(Pictured::Nothing, Pictured::Read);

        Some(Self {
            folder: folder.clone(),
            name,
            at: visit.at,
            is_gone,
            picture,
            standing: (!is_gone).then_some(Standing::Reading),
        })
    }

    fn texture(&mut self, ui: &Ui) -> Option<&TextureHandle> {
        if let Pictured::Read(image) = &self.picture {
            let named = format!("project {}", self.folder.display());
            let shown = ui
                .ctx()
                .load_texture(named, image.clone(), TextureOptions::LINEAR);

            self.picture = Pictured::Shown(shown);
        }

        match &self.picture {
            Pictured::Shown(shown) => Some(shown),
            Pictured::Nothing | Pictured::Read(_) => None,
        }
    }

    fn when(&self) -> String {
        let Some(at) = self.at else {
            return "Opened a while ago".to_owned();
        };
        let since = SystemTime::now().duration_since(at).unwrap_or_default();

        format!("Opened {} ago", ago(since))
    }

    fn show(&mut self, ui: &mut Ui, width: f32, asks: &mut Vec<Ask>) {
        let inner_width = width - 2.0 * look::PAD;
        let picture_height = (inner_width * 9.0 / 16.0 / look::SMALL).round() * look::SMALL;
        let height =
            2.0 * look::PAD + picture_height + look::SMALL + LINES_UNDER_THE_PICTURE * look::ROW;
        let sense = if self.is_gone {
            Sense::hover()
        } else {
            Sense::click()
        };

        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let response = response.on_hover_text(self.folder.display().to_string());

        let is_lit = !self.is_gone && response.hovered();
        let fill = if !self.is_gone && response.is_pointer_button_down_on() {
            look::PRESSED
        } else if is_lit {
            look::RAISED
        } else {
            Color32::TRANSPARENT
        };

        ui.painter().rect_filled(rect, look::ROUND, fill);
        look::ring(ui, &response, rect);
        look::named(ui, &response, &self.name);

        let inner = rect.shrink(look::PAD);
        let well = Rect::from_min_size(inner.min, vec2(inner.width(), picture_height));

        let lines = inner.with_min_y(well.bottom() + look::SMALL);
        let line = |at: f32| {
            Rect::from_min_size(
                pos2(lines.left(), lines.top() + at * look::ROW),
                vec2(lines.width(), look::ROW),
            )
        };

        self.picture_in(ui, well);

        let (name_colour, folder_colour) = if self.is_gone {
            (look::QUIET, look::WARNING)
        } else if is_lit {
            (look::BRIGHT, look::QUIET)
        } else {
            (look::TEXT, look::DIM)
        };
        let name_line = line(0.0);
        let takes_off_at = Rect::from_min_size(
            pos2(name_line.right() - look::CONTROL, name_line.top()),
            vec2(look::CONTROL, look::CONTROL),
        );

        written(
            ui,
            name_line.with_max_x(takes_off_at.left() - look::GAP),
            RichText::new(&self.name)
                .family(look::medium())
                .color(name_colour),
        );
        written(
            ui,
            line(1.0),
            RichText::new(self.folder.display().to_string()).color(folder_colour),
        );

        if self.is_gone {
            written(ui, line(2.0), RichText::new(IS_GONE).color(look::WARNING));
        } else {
            written(ui, line(2.0), RichText::new(self.when()).color(look::QUIET));
        }

        self.history_in(
            ui,
            std::array::from_fn(|at| line(3.0 + at as f32)),
            name_colour,
        );

        let said = takes_off(&self.name);
        let taken_off = ui
            .scope_builder(UiBuilder::new().max_rect(takes_off_at), |ui| {
                look::icon_button(ui, Icon::Close, &said).on_hover_text(&said)
            })
            .inner;

        if taken_off.clicked() {
            asks.push(Ask::TakeOff(self.folder.clone()));
        } else if response.clicked() {
            asks.push(Ask::OpenThis(self.folder.clone()));
        }
    }

    fn history_in(&self, ui: &Ui, lines: [Rect; HISTORY_LINES], colour: Color32) {
        match &self.standing {
            None => {}

            Some(Standing::Reading) => {
                written(ui, lines[0], RichText::new(READING).color(look::DIM))
            }

            Some(Standing::NotInGit) => {
                written(ui, lines[0], RichText::new(NOT_IN_GIT).color(look::DIM));
            }

            Some(Standing::Unreadable) => {
                written(ui, lines[0], RichText::new(UNREADABLE).color(look::WARNING));
            }

            Some(Standing::Kept(kept)) => kept_in(ui, lines, kept, colour),
        }
    }

    fn picture_in(&mut self, ui: &Ui, well: Rect) {
        let is_gone = self.is_gone;

        ui.painter().rect_filled(well, look::ROUND, look::INPUT);

        let Some(shown) = self.texture(ui) else {
            ui.painter().text(
                well.center(),
                Align2::CENTER_CENTER,
                "No picture yet",
                TextStyle::Small.resolve(ui.style()),
                look::DIM,
            );

            return;
        };

        let tint = if is_gone {
            Color32::WHITE.gamma_multiply(PICTURE_OF_WHAT_IS_GONE)
        } else {
            Color32::WHITE
        };
        let [across, down] = shown.resolution().map(|side| side.max(1) as f32);

        let uv = covering(across / down, well.width() / well.height().max(1.0));

        ui.painter()
            .add(RectShape::filled(well, look::ROUND, tint).with_texture(shown.id(), uv));
    }
}

fn covering(picture: f32, well: f32) -> Rect {
    if picture > well {
        let kept = well / picture;

        Rect::from_min_max(pos2((1.0 - kept) / 2.0, 0.0), pos2((1.0 + kept) / 2.0, 1.0))
    } else {
        let kept = picture / well;

        Rect::from_min_max(pos2(0.0, (1.0 - kept) / 2.0), pos2(1.0, (1.0 + kept) / 2.0))
    }
}

fn kept_in(ui: &Ui, lines: [Rect; HISTORY_LINES], kept: &Kept, colour: Color32) {
    let branch = RichText::new(kept.branch()).color(colour);

    match kept.tracking_said() {
        Some(said) => written_beside(ui, lines[0], branch, RichText::new(said).color(look::QUIET)),
        None => written(ui, lines[0], branch),
    }

    let uncommitted = if kept.changes == 0 {
        look::DIM
    } else {
        look::WARNING
    };

    written(
        ui,
        lines[1],
        RichText::new(kept.uncommitted()).color(uncommitted),
    );

    if kept.commits.is_empty() {
        written(ui, lines[2], RichText::new(NO_COMMITS).color(look::DIM));
    }

    for (line, commit) in lines[2..].iter().zip(&kept.commits) {
        written_beside(
            ui,
            *line,
            RichText::new(&commit.summary).color(look::QUIET),
            RichText::new(how_long_ago(commit)).color(look::DIM),
        );
    }
}

fn written_beside(ui: &Ui, rect: Rect, said: RichText, beside: RichText) {
    let wide = WidgetText::from(beside.clone())
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size()
        .x
        .min(rect.width().max(0.0));
    let aside = rect.with_min_x(rect.right() - wide);

    written(ui, rect.with_max_x(aside.left() - look::GAP), said);
    written(ui, aside, beside);
}

fn written(ui: &Ui, rect: Rect, said: RichText) {
    let galley = WidgetText::from(said).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        rect.width().max(0.0),
        TextStyle::Body,
    );
    let start = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;

    ui.painter_at(rect).galley(start, galley, look::TEXT);
}

fn heading(ui: &mut Ui, said: &str) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::SECTION), Sense::hover());

    written(
        ui,
        rect.with_min_x(rect.left() + look::PAD),
        look::title(said),
    );
}

fn band(ui: &mut Ui, icon: Icon, name: &str, said: &str) -> Response {
    let within = RichText::new(said).color(look::QUIET);
    let button = Button::selectable(
        false,
        (icon.atom(), name, within.atom_shrink(true), Atom::grow()),
    )
    .min_size(vec2(ui.available_width(), look::ROW))
    .truncate();

    ui.add(button).on_hover_text(said)
}

impl Hub {
    pub fn of(visits: &[Visit], album: &Album, bench: &Bench) -> Self {
        let mut cards: Vec<Card> = visits
            .iter()
            .filter_map(|visit| Card::of(visit, album, bench))
            .collect();

        let folders = cards
            .iter()
            .filter(|card| !card.is_gone)
            .map(|card| card.folder.clone())
            .collect();
        let histories = bench
            .tried(Histories::of(folders, bench.answers_git_at_once))
            .unwrap_or_else(|| {
                for card in cards.iter_mut().filter(|card| !card.is_gone) {
                    card.standing = Some(Standing::Unreadable);
                }

                Histories::nowhere()
            });

        Self { cards, histories }
    }

    pub fn looks_again(&mut self) {
        self.histories.looks_again();
    }

    #[cfg(test)]
    pub fn standing_of(&self, folder: &Path) -> Option<&Standing> {
        self.cards
            .iter()
            .find(|card| card.folder == folder)?
            .standing
            .as_ref()
    }

    fn hears_of_the_histories(&mut self) {
        for (folder, standing) in self.histories.hears() {
            if let Some(card) = self.cards.iter_mut().find(|card| card.folder == folder) {
                card.standing = Some(standing);
            }
        }
    }

    pub fn takes_off(&mut self, folder: &Path) {
        self.cards.retain(|card| card.folder != folder);
    }

    pub fn show(&mut self, ui: &mut Ui, asks: &mut Vec<Ask>) {
        self.hears_of_the_histories();

        let whole = ui.available_rect_before_wrap();

        ui.painter().rect_filled(whole, 0.0, look::PANEL);

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let room = ui.available_width();
            let width = (room - 2.0 * look::INDENT).clamp(0.0, WIDEST);

            let aside = ((room - width) / 2.0).round();

            ui.add_space(look::INDENT);
            ui.horizontal_top(|ui| {
                ui.add_space(aside);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    self.shown_within(ui, width, asks);
                });
            });
            ui.add_space(look::INDENT);
        });
    }

    fn shown_within(&mut self, ui: &mut Ui, width: f32, asks: &mut Vec<Ask>) {
        heading(ui, BEGINS);

        for (template, name, said, icon) in TEMPLATES {
            if band(ui, icon, name, said).clicked() {
                asks.push(Ask::NewProject(template));
            }
        }

        if band(
            ui,
            Icon::Folder,
            OPENS_ANOTHER,
            "A project or a scene not on the list",
        )
        .clicked()
        {
            asks.push(Ask::Open);
        }

        ui.add_space(look::SECTION);
        heading(ui, OPENED_BEFORE);

        if self.cards.is_empty() {
            look::quiet(ui, "No projects opened yet");

            return;
        }

        let card = CARD.min(width);
        let across = ((width + look::SPACE) / (card + look::SPACE))
            .floor()
            .max(1.0) as usize;

        for row in self.cards.chunks_mut(across) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = look::SPACE;

                for card_of_one in row {
                    card_of_one.show(ui, card, asks);
                }
            });
            ui.add_space(look::SMALL);
        }
    }
}
