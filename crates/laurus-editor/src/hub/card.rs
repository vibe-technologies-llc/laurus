use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use egui::{
    Align2, Button, Color32, ColorImage, CornerRadius, FontId, Rect, Response, Sense, TextStyle,
    TextureHandle, TextureOptions, Ui, epaint::RectShape, pos2, vec2,
};
use laurus_runtime::Opened;

use super::{
    IS_GONE,
    album::Album,
    history::{COMMITS_SHOWN, Kept, NO_COMMITS, NOT_IN_GIT, READING, Standing, UNREADABLE},
    takes_off,
};
use crate::{
    bench::{Ask, Bench},
    dialog::ago,
    glyph::Icon,
    look,
    memory::Visit,
    panels::git::how_long_ago,
};

pub const NO_PICTURE: &str = "No picture yet";
pub const OPENS_THE_LATEST: &str = "Open project";
pub const CARD: f32 = 232.0;

const SCENE_FILE: &str = "toml";
const PICTURE_OF_WHAT_IS_GONE: f32 = 0.4;
const LINE: f32 = 20.0;
const NAME: f32 = 28.0;
const SHARE_OF_THE_PICTURE: f32 = 0.58;
const LEAST_HIGH: f32 = 272.0;
const MOST_HIGH: f32 = 340.0;
const LINES_OF_A_CARD: usize = 3;
const OPENS: egui::Vec2 = vec2(128.0, look::SECTION);

enum Pictured {
    Nothing,
    Read(ColorImage),
    Shown(TextureHandle),
}

struct Said {
    said: String,
    aside: Option<String>,
    colour: Color32,
}

pub struct Card {
    pub folder: PathBuf,
    pub name: String,
    at: Option<SystemTime>,
    pub is_gone: bool,
    picture: Pictured,
    pub standing: Option<Standing>,
}

fn named_by_its_folder(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub fn from_home(folder: &Path) -> String {
    let home = std::env::home_dir().filter(|home| !home.as_os_str().is_empty());
    let within = home.and_then(|home| Some(Path::new("~").join(folder.strip_prefix(home).ok()?)));

    within.as_deref().unwrap_or(folder).display().to_string()
}

fn wide(ui: &Ui, said: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(said.to_owned(), small(), look::QUIET)
        .size()
        .x
}

fn small() -> FontId {
    FontId::proportional(look::SMALL_TYPE)
}

pub fn by_its_end(ui: &Ui, path: &str, room: f32) -> String {
    if wide(ui, path) <= room {
        return path.to_owned();
    }

    path.match_indices('/')
        .skip(1)
        .map(|(at, _)| format!("…{}", &path[at..]))
        .find(|shorter| wide(ui, shorter) <= room)
        .unwrap_or_else(|| path.to_owned())
}

impl Said {
    fn plain(said: impl Into<String>, colour: Color32) -> Self {
        Self {
            said: said.into(),
            aside: None,
            colour,
        }
    }

    fn show(&self, ui: &Ui, within: Rect) {
        let mut words = within;

        if let Some(aside) = &self.aside {
            let beside = within.with_min_x(within.right() - wide(ui, aside).min(within.width()));

            look::said_in(ui, beside, aside, look::DIM, small());
            words.max.x = beside.left() - look::PAD;
        }

        look::said_in(ui, words, &self.said, self.colour, small());
    }
}

impl Card {
    pub fn of(visit: &Visit, album: &Album, bench: &Bench) -> Option<Self> {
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

    fn laid(&self, ui: &mut Ui, size: egui::Vec2) -> (Rect, Response) {
        let sense = if self.is_gone {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);

        let fill = if self.is_gone || response.is_pointer_button_down_on() {
            look::PRESSED
        } else if response.hovered() {
            look::HOVERED
        } else {
            look::RAISED
        };

        ui.painter().rect_filled(rect, look::FLOATS, fill);
        look::named(ui, &response, &self.name);

        (rect, response)
    }

    fn takes_itself_off(&self, ui: &mut Ui, right_top: egui::Pos2, is_seen: bool) -> bool {
        let said = takes_off(&self.name);
        let within = Rect::from_min_size(
            right_top - vec2(look::CONTROL, 0.0),
            vec2(look::CONTROL, look::CONTROL),
        );

        look::icon_seen_when(ui, within, (Icon::Close, &said), is_seen)
            .on_hover_text(&said)
            .clicked()
    }

    pub fn show_first(&mut self, ui: &mut Ui, width: f32, asks: &mut Vec<Ask>) {
        let pictured = (width * SHARE_OF_THE_PICTURE).round();
        let high = ((pictured * 9.0 / 16.0 / look::SMALL).round() * look::SMALL)
            .clamp(LEAST_HIGH, MOST_HIGH);

        let (rect, response) = self.laid(ui, vec2(width, high));
        let (well, told) = rect.split_left_right_at_x(rect.left() + pictured);
        let round = CornerRadius {
            ne: 0,
            se: 0,
            ..look::FLOATS
        };

        self.picture_in(ui, well, round);

        let inner = told.shrink(look::INDENT);
        let name = inner.with_max_y(inner.top() + NAME);

        look::said_in(
            ui,
            name.with_max_x(name.right() - look::CONTROL - look::GAP),
            &self.name,
            look::BRIGHT,
            FontId::new(look::TITLE, look::strong()),
        );

        let mut top = name.bottom();

        let mut line = |high: f32| {
            let within = Rect::from_x_y_ranges(inner.x_range(), top..=top + high);

            top += high;
            within
        };
        let folder = by_its_end(ui, &from_home(&self.folder), inner.width());

        Said::plain(folder, look::QUIET).show(ui, line(LINE));
        Said::plain(self.when(), look::QUIET).show(ui, line(LINE));
        line(look::PAD);

        for said in self.stands_in_git() {
            said.show(ui, line(LINE));
        }

        line(look::SMALL);

        for said in self.commits() {
            said.show(ui, line(LINE));
        }

        let opens = ui.put(
            Rect::from_min_size(inner.left_bottom() - vec2(0.0, OPENS.y), OPENS),
            |ui: &mut Ui| look::primary(ui, true, Button::new(OPENS_THE_LATEST)),
        );

        look::ring(ui, &response, rect);

        if self.takes_itself_off(ui, inner.right_top(), response.hovered()) {
            asks.push(Ask::TakeOff(self.folder.clone()));
        } else if response.clicked() || opens.clicked() {
            asks.push(Ask::OpenThis(self.folder.clone()));
        }

        response.on_hover_text(self.folder.display().to_string());
        ui.advance_cursor_after_rect(rect);
    }

    pub fn show(&mut self, ui: &mut Ui, width: f32, asks: &mut Vec<Ask>) {
        let pictured = (width * 9.0 / 16.0 / look::SMALL).round() * look::SMALL;
        let told = look::PAD + look::CONTROL + LINES_OF_A_CARD as f32 * LINE + look::PAD;

        let (rect, response) = self.laid(ui, vec2(width, pictured + told));
        let (well, told) = rect.split_top_bottom_at_y(rect.top() + pictured);
        let round = CornerRadius {
            sw: 0,
            se: 0,
            ..look::FLOATS
        };

        self.picture_in(ui, well, round);

        let inner = told.shrink2(vec2(look::SPACE, look::PAD));
        let name = inner.with_max_y(inner.top() + look::CONTROL);
        let colour = if self.is_gone {
            look::QUIET
        } else {
            look::TEXT
        };

        look::named_in(
            ui,
            name.with_max_x(name.right() - look::CONTROL),
            &self.name,
            colour,
            look::medium(),
        );

        let folder = Said::plain(
            by_its_end(ui, &from_home(&self.folder), inner.width()),
            look::QUIET,
        );
        let lines = if self.is_gone {
            vec![folder, Said::plain(IS_GONE, look::WARNING)]
        } else {
            std::iter::once(folder)
                .chain([Said::plain(self.when(), look::QUIET)])
                .chain(self.in_a_line())
                .collect()
        };

        for (at, said) in lines.iter().take(LINES_OF_A_CARD).enumerate() {
            said.show(
                ui,
                Rect::from_min_size(
                    pos2(inner.left(), name.bottom() + at as f32 * LINE),
                    vec2(inner.width(), LINE),
                ),
            );
        }

        look::ring(ui, &response, rect);

        let is_seen = self.is_gone || ui.rect_contains_pointer(rect);

        if self.takes_itself_off(ui, name.right_top() + vec2(look::SMALL, 0.0), is_seen) {
            asks.push(Ask::TakeOff(self.folder.clone()));
        } else if response.clicked() {
            asks.push(Ask::OpenThis(self.folder.clone()));
        }

        let commits: Vec<String> = self
            .commits()
            .into_iter()
            .map(|said| match said.aside {
                Some(aside) => format!("{}, {aside}", said.said),
                None => said.said,
            })
            .collect();

        response.on_hover_text(format!(
            "{}\n\n{}",
            self.folder.display(),
            commits.join("\n")
        ));
    }

    fn in_a_line(&self) -> Option<Said> {
        match self.standing.as_ref()? {
            Standing::Kept(kept) => Some(Said {
                said: kept.branch(),
                aside: Some(kept.uncommitted()),
                colour: look::QUIET,
            }),

            _ => self.stands_in_git().into_iter().next(),
        }
    }

    fn stands_in_git(&self) -> Vec<Said> {
        match &self.standing {
            None => Vec::new(),
            Some(Standing::Reading) => vec![Said::plain(READING, look::DIM)],
            Some(Standing::NotInGit) => vec![Said::plain(NOT_IN_GIT, look::DIM)],
            Some(Standing::Unreadable) => vec![Said::plain(UNREADABLE, look::WARNING)],

            Some(Standing::Kept(kept)) => vec![
                Said {
                    said: kept.branch(),
                    aside: kept.tracking_said(),
                    colour: look::TEXT,
                },
                Said::plain(
                    kept.uncommitted(),
                    if kept.changes == 0 {
                        look::DIM
                    } else {
                        look::WARNING
                    },
                ),
            ],
        }
    }

    fn commits(&self) -> Vec<Said> {
        let Some(Standing::Kept(Kept { commits, .. })) = &self.standing else {
            return Vec::new();
        };

        if commits.is_empty() {
            return vec![Said::plain(NO_COMMITS, look::DIM)];
        }

        commits
            .iter()
            .take(COMMITS_SHOWN)
            .map(|commit| Said {
                said: commit.summary.clone(),
                aside: Some(how_long_ago(commit)),
                colour: look::QUIET,
            })
            .collect()
    }

    fn picture_in(&mut self, ui: &Ui, well: Rect, round: CornerRadius) {
        let is_gone = self.is_gone;

        ui.painter().rect_filled(well, round, look::INPUT);

        let Some(shown) = self.texture(ui) else {
            ui.painter().text(
                well.center(),
                Align2::CENTER_CENTER,
                NO_PICTURE,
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
            .add(RectShape::filled(well, round, tint).with_texture(shown.id(), uv));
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
