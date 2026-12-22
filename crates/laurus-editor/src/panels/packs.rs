use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use egui::{
    Align, Button, ColorImage, Frame, Image, Label, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, TextureHandle, TextureOptions, Ui, UiBuilder, vec2,
};
use laurus_asset::{Pack, Picture, files, shown_in_srgb};
use laurus_runtime::{MANIFEST, is_cooked, manifest_of, packs_in};
use laurus_scene::{Credit, Manifest, Sort};

use super::files::shows_a_picture;
use crate::{
    bench::Bench,
    dragging::{Does, Load, Mark, Refused, Would},
    files::Kind,
    glyph::Icon,
    look::{self, Marked, ROW},
    pictured::{Look, Pictured},
};

pub const ADDS_IT: &str = "Add to the project";
pub const IN_THE_PROJECT: &str = "In the project";
pub const TAKES_IT_OUT: &str = "Take out of the project";
pub const IS_BEING_COPIED: &str = "It is being copied into the project";

const MOST_BYTES_OF_A_PICTURE: u64 = 1 << 24;
const MOST_TEXELS_ACROSS: u32 = 256;
const HIGHEST_PICTURE: f32 = 128.0;
const MOST_SHOWN_OF_WHAT_IT_HOLDS: usize = 4;
const ROOM_FOR_DETAILS_BESIDE: f32 = 560.0;
const SHARE_OF_THE_LIST: f32 = 0.5;
const RELEASE_BESIDE_THE_NAME: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lies {
    Used,
    Kept,
    Offered,
}

struct Listed {
    path: PathBuf,
    name: String,
    lies: Lies,
    manifest: Option<Manifest>,
    files: Vec<String>,
    shows: Vec<(PathBuf, Kind)>,
}

type Looked = (Option<PathBuf>, Vec<String>);

#[derive(Default)]
pub struct Packs {
    listed: Vec<Listed>,
    looked: Option<Looked>,
    chosen: Option<PathBuf>,
    picture: Option<(PathBuf, Option<TextureHandle>)>,
}

fn stem_of(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn shown_of(pack: &Path, files: &[String]) -> Vec<(PathBuf, Kind)> {
    let all_of = |kind: Kind| -> Vec<&String> {
        files
            .iter()
            .filter(|file| Kind::of(Path::new(file)) == Some(kind))
            .collect()
    };

    [Kind::Model, Kind::Picture]
        .into_iter()
        .map(|kind| (kind, all_of(kind)))
        .find(|(_, found)| !found.is_empty())
        .map(|(kind, found)| {
            let shown = found.len().min(MOST_SHOWN_OF_WHAT_IT_HOLDS);

            (0..shown)
                .map(|at| (pack.join(found[at * found.len() / shown]), kind))
                .collect()
        })
        .unwrap_or_default()
}

fn shows_what_it_holds(ui: &mut Ui, shows: &[(PathBuf, Kind)], pictured: &mut Pictured) {
    let now = ui.input(|input| input.time);
    let looks: Vec<(Look, Kind)> = shows
        .iter()
        .map(|(path, kind)| (pictured.look(now, path, *kind), *kind))
        .filter(|(look, _)| !matches!(look, Look::Unpictured(_)))
        .collect();

    if looks.is_empty() {
        return;
    }

    let gaps = (MOST_SHOWN_OF_WHAT_IT_HOLDS - 1) as f32 * look::SMALL;
    let side = ((ui.available_width() - gaps) / MOST_SHOWN_OF_WHAT_IT_HOLDS as f32)
        .floor()
        .min(HIGHEST_PICTURE);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::SMALL;

        for (look, kind) in looks {
            let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());

            ui.painter().rect_filled(rect, look::ROUND, look::INPUT);

            match look {
                Look::Picture { texture, size } => {
                    shows_a_picture(ui, rect, texture, size, false);
                }

                Look::Icon | Look::Unpictured(_) => {
                    kind.glyph().paint(ui.painter(), rect.center(), look::QUIET);
                }
            }
        }
    });
}

fn listed_as(path: PathBuf, lies: Lies) -> Listed {
    let manifest = manifest_of(&path)
        .inspect_err(|error| {
            tracing::debug!(
                error = error as &dyn std::error::Error,
                pack = %path.display(),
                "a pack says nothing of what it holds"
            );
        })
        .ok();
    let files: Vec<String> = Pack::opened(&path)
        .map(|pack| {
            pack.names()
                .filter(|name| *name != MANIFEST && !is_cooked(name))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    Listed {
        name: stem_of(&path),
        shows: shown_of(&path, &files),
        path,
        lies,
        manifest,
        files,
    }
}

fn looked_at(bench: &Bench) -> Looked {
    let used = bench
        .document
        .as_ref()
        .map(|document| document.packs().to_vec())
        .unwrap_or_default();

    (
        bench.project.as_ref().map(|project| project.folder.clone()),
        used,
    )
}

fn listed(bench: &Bench) -> Vec<Listed> {
    let (_, used) = looked_at(bench);
    let mut all = Vec::new();

    if let Some(project) = &bench.project {
        for name in &used {
            all.push(listed_as(project.pack_file(name), Lies::Used));
        }

        for path in project.packs_kept() {
            if !used.contains(&stem_of(&path)) {
                all.push(listed_as(path, Lies::Kept));
            }
        }
    }

    for path in packs_in(&bench.folders.packs) {
        if !all
            .iter()
            .any(|listed| listed.path == path || listed.name == stem_of(&path))
        {
            all.push(listed_as(path, Lies::Offered));
        }
    }

    all
}

pub fn shrunk(picture: &Picture, most_across: u32) -> ColorImage {
    let step = picture
        .width
        .max(picture.height)
        .div_ceil(most_across.max(1))
        .max(1);
    let [width, height] = [picture.width, picture.height].map(|side| side.div_ceil(step));

    let mut bytes = Vec::with_capacity((width * height * 4) as usize);

    for y in 0..height {
        for x in 0..width {
            let mut sum = [0_u32; 4];
            let mut count = 0;

            for under in (y * step)..((y + 1) * step).min(picture.height) {
                for across in (x * step)..((x + 1) * step).min(picture.width) {
                    let texel = picture.pixels[(under * picture.width + across) as usize];

                    for (part, of) in sum.iter_mut().zip(texel) {
                        *part += u32::from(of);
                    }

                    count += 1;
                }
            }

            bytes.extend(sum.map(|part| (part / count.max(1)) as u8));
        }
    }

    ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &bytes)
}

fn picture_of(ui: &Ui, pack: &Path, file: &str) -> Option<TextureHandle> {
    let path = pack.join(file);

    if files::bytes_of(&path).ok()? > MOST_BYTES_OF_A_PICTURE {
        return None;
    }

    let picture = shown_in_srgb(&files::read(&path).ok()?)
        .inspect_err(|error| {
            tracing::debug!(
                error = error as &dyn std::error::Error,
                picture = %path.display(),
                "the picture of a pack could not be read"
            );
        })
        .ok()?;

    Some(ui.ctx().load_texture(
        format!("pack {}", pack.display()),
        shrunk(&picture, MOST_TEXELS_ACROSS),
        TextureOptions::LINEAR,
    ))
}

fn credited(credit: &Credit) -> String {
    let mut said = credit.licence.as_ref().map_or_else(
        || "Under no licence it names".to_owned(),
        |licence| format!("Under {licence}"),
    );

    if let Some(by) = &credit.by {
        said.push_str(&format!(", by {by}"));
    }

    if let Some(from) = &credit.from {
        said.push_str(&format!(", from {from}"));
    }

    said
}

fn sort_of(manifest: &Manifest, file: &str) -> Sort {
    manifest
        .files
        .get(file)
        .map_or_else(|| Sort::of(file), |item| item.is)
}

fn held(listed: &Listed, manifest: &Manifest) -> String {
    let said: Vec<String> = Sort::ALL
        .into_iter()
        .filter_map(|sort| {
            let many = listed
                .files
                .iter()
                .filter(|file| sort_of(manifest, file) == sort)
                .count();
            let word = match sort {
                Sort::Model => "model",
                Sort::Material => "material",
                Sort::Sound => "sound",
                Sort::Prefab => "prefab",
                Sort::Script => "script",
                Sort::Picture => "picture",
                Sort::Font => "font",
                Sort::Other => "other file",
            };

            match many {
                0 => None,
                1 => Some(format!("1 {word}")),
                _ => Some(format!("{many} {word}s")),
            }
        })
        .collect();

    if said.is_empty() {
        "Holds nothing".to_owned()
    } else {
        format!("Holds {}", said.join(", "))
    }
}

fn under_licences(listed: &Listed, manifest: &Manifest) -> BTreeMap<String, usize> {
    let mut licences = BTreeMap::new();

    for file in &listed.files {
        let licence = manifest.credit_of(file).licence.map_or_else(
            || "no licence it names".to_owned(),
            |licence| licence.to_string(),
        );

        *licences.entry(licence).or_insert(0) += 1;
    }

    licences
}

fn line(ui: &mut Ui, said: impl Into<RichText>) {
    ui.add(Label::new(said.into()).wrap());
}

impl Packs {
    pub fn look_again(&mut self) {
        self.looked = None;
        self.picture = None;
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, pictured: &mut Pictured) {
        let looked = looked_at(bench);

        if self.looked.as_ref() != Some(&looked) {
            self.listed = listed(bench);
            self.looked = Some(looked);
        }

        ui.spacing_mut().item_spacing.y = 0.0;

        look::head(ui, |ui| {
            let said = match self.listed.len() {
                0 => "No packs".to_owned(),
                1 => "1 pack".to_owned(),
                many => format!("{many} packs"),
            };

            ui.label(RichText::new(said).color(look::QUIET));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if look::icon_button(ui, Icon::Refresh, "Look for packs again")
                    .on_hover_text("Look for packs again")
                    .clicked()
                {
                    self.look_again();
                }
            });
        });
        look::rule(ui);

        if self.listed.is_empty() {
            look::nothing(
                ui,
                Icon::Pack,
                "No packs in the project or the library",
                "Import a pack to put its models, materials and prefabs in the project",
            );

            return;
        }

        let carries_a_pack = matches!(bench.dragging.load(), Some(Load::Pack { .. }));

        let room = ui.available_rect_before_wrap();
        let is_beside = self.shown().is_some() && room.width() >= ROOM_FOR_DETAILS_BESIDE;

        let (list, beside) = if is_beside {
            room.split_left_right_at_fraction(SHARE_OF_THE_LIST)
        } else {
            (room, room)
        };

        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            self.lists(ui, bench, pictured, (carries_a_pack, !is_beside));
        });

        if is_beside {
            ui.painter().vline(
                beside.left(),
                beside.y_range(),
                look::hairline(ui.ctx(), look::LINE),
            );
            ui.scope_builder(UiBuilder::new().max_rect(beside), |ui| {
                ScrollArea::vertical()
                    .id_salt("of a pack")
                    .auto_shrink(false)
                    .show(ui, |ui| self.details(ui, bench, pictured));
            });
        }
    }

    fn shown(&self) -> Option<usize> {
        let chosen = self.chosen.as_ref()?;

        self.listed.iter().position(|listed| listed.path == *chosen)
    }

    fn lists(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        pictured: &mut Pictured,
        (carries_a_pack, tells_below): (bool, bool),
    ) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (heading, of) in [
                (IN_THE_PROJECT, &[Lies::Used, Lies::Kept][..]),
                ("In the library", &[Lies::Offered][..]),
            ] {
                let rows: Vec<usize> = (0..self.listed.len())
                    .filter(|at| of.contains(&self.listed[*at].lies))
                    .collect();
                let is_the_project = heading == IN_THE_PROJECT;
                let top = ui.cursor().top();

                if rows.is_empty() && !(is_the_project && carries_a_pack) {
                    continue;
                }

                ui.horizontal(|ui| {
                    ui.add_space(look::SPACE);
                    ui.add_sized(vec2(0.0, look::SECTION), Label::new(look::eyebrow(heading)));
                });

                for at in rows {
                    self.row(ui, at);
                }

                if is_the_project {
                    let rect =
                        Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());

                    takes_a_pack(ui, bench, rect);
                }
            }

            if tells_below && self.shown().is_some() {
                look::rule(ui);
                self.details(ui, bench, pictured);
            }
        });
    }

    fn row(&mut self, ui: &mut Ui, at: usize) {
        let listed = &self.listed[at];
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        let is_chosen = self.chosen.as_ref() == Some(&listed.path);

        if listed.lies != Lies::Used {
            response.dnd_set_drag_payload(Load::Pack {
                path: listed.path.clone(),
                name: listed.name.clone(),
            });
        }

        let name = listed
            .manifest
            .as_ref()
            .map_or(listed.name.as_str(), |manifest| manifest.name.as_str());
        let aside = match (listed.lies, &listed.manifest) {
            (Lies::Kept, _) => Some("not used".to_owned()),
            (Lies::Used, None) if !listed.path.is_file() => Some("missing".to_owned()),
            (_, Some(manifest)) => manifest.release.clone(),
            (_, None) => None,
        };

        look::named(
            ui,
            &response,
            &aside
                .as_ref()
                .map_or_else(|| name.to_owned(), |aside| format!("{name}, {aside}")),
        );
        look::band(
            ui,
            &response,
            if is_chosen {
                Marked::Foremost
            } else {
                Marked::Not
            },
        );

        let icon = rect.left_center() + vec2(look::SPACE + look::ICON * 0.5, 0.0);
        let mut named = rect.with_max_x(rect.right() - look::PAD);

        Icon::Pack.paint(ui.painter(), icon, look::QUIET);
        named.min.x = icon.x + look::ICON * 0.5 + look::GAP;

        if let Some(aside) = aside.filter(|_| rect.width() >= RELEASE_BESIDE_THE_NAME) {
            let beside = named.with_min_x(named.right() - look::INDENT * 5.0);

            named.max.x = beside.left() - look::GAP;
            look::figure(ui, beside, &aside, look::DIM);
        }

        let is_cut_short = look::name(ui, named, name, look::TEXT);
        let response = if is_cut_short {
            response.on_hover_text(name)
        } else {
            response
        };

        if response.clicked() {
            self.chosen = Some(listed.path.clone());
        }
    }

    fn details(&mut self, ui: &mut Ui, bench: &mut Bench, pictured: &mut Pictured) {
        let Some(at) = self.shown() else {
            return;
        };
        let Self {
            listed, picture, ..
        } = self;

        let listed = &listed[at];

        Frame::new()
            .inner_margin(Margin::same(look::SPACE as i8))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = look::SMALL;

                let Some(manifest) = &listed.manifest else {
                    shows_what_it_holds(ui, &listed.shows, pictured);
                    line(ui, look::title(&listed.name));
                    line(
                        ui,
                        RichText::new("Says nothing of what it holds or where it came from")
                            .color(look::DIM),
                    );
                    offers(ui, bench, listed.lies, &listed.name, &listed.path);

                    return;
                };

                let is_pictured = picture.as_ref().is_some_and(|(of, _)| *of == listed.path);

                if !is_pictured {
                    let loaded = manifest
                        .picture
                        .as_deref()
                        .and_then(|file| picture_of(ui, &listed.path, file));

                    *picture = Some((listed.path.clone(), loaded));
                }

                if let Some((_, Some(picture))) = picture {
                    let size = picture.resolution_vec2();
                    let shown = size * (HIGHEST_PICTURE / size.y.max(1.0));
                    let shown = shown * (ui.available_width() / shown.x).min(1.0);

                    ui.add(Image::new((picture.id(), shown)));
                } else {
                    shows_what_it_holds(ui, &listed.shows, pictured);
                }

                let release = manifest
                    .release
                    .as_ref()
                    .map(|release| format!(" {release}"))
                    .unwrap_or_default();

                line(ui, look::title(format!("{}{release}", manifest.name)));
                line(ui, RichText::new(held(listed, manifest)).color(look::QUIET));
                line(
                    ui,
                    RichText::new(credited(&manifest.credit)).color(look::QUIET),
                );

                for (licence, many) in under_licences(listed, manifest) {
                    let files = if many == 1 { "file" } else { "files" };

                    line(
                        ui,
                        RichText::new(format!("{many} {files} under {licence}")).color(look::DIM),
                    );
                }

                for text in manifest.licence_texts() {
                    line(
                        ui,
                        RichText::new(format!("Carries its licence in {text}")).color(look::DIM),
                    );
                }

                offers(ui, bench, listed.lies, &listed.name, &listed.path);
            });
    }
}

fn takes_a_pack(ui: &Ui, bench: &mut Bench, rect: Rect) {
    let Some(Load::Pack { name, .. }) = bench.dragging.over(ui, rect) else {
        return;
    };
    let would = match (&bench.project, &bench.document) {
        (None, _) => Would::Not(Refused::NoProject),
        (_, None) => Would::Not(Refused::NoScene),

        (Some(_), Some(document)) if document.packs().contains(name) => {
            Would::Not(Refused::IsUsed(name.clone()))
        }

        (Some(_), Some(_)) => Would::Do(Does::AddsThePack(name.clone())),
    };

    if let Some(Load::Pack { path, .. }) = bench.dragging.aims(ui, Mark::Around(rect), would) {
        bench.adds_a_pack(&path);
    }
}

fn offers(ui: &mut Ui, bench: &mut Bench, lies: Lies, name: &str, path: &Path) {
    let Some(document) = &bench.document else {
        return;
    };

    let is_used = document.packs().iter().any(|used| used == name);

    if bench.project.is_none() {
        line(
            ui,
            RichText::new("Open a project to add a pack to it").color(look::DIM),
        );

        return;
    }

    if lies == Lies::Used {
        if ui.add(Button::new(TAKES_IT_OUT)).clicked() {
            bench.takes_out_a_pack(name);
        }
    } else if bench.bringing.brings_the_pack(path) {
        line(ui, RichText::new(IS_BEING_COPIED).color(look::DIM));
    } else if is_used {
        line(
            ui,
            RichText::new("The project uses another pack of this name").color(look::DIM),
        );
    } else if look::primary(ui, true, Button::new(ADDS_IT)).clicked() {
        bench.adds_a_pack(path);
    }
}
