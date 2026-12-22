use std::{borrow::Cow, cmp::Reverse};

use egui::{Color32, Rect, ScrollArea, Sense, Ui, vec2};
use laurus_render::{Gpu, HeldFor, Room, Weight};
use laurus_runtime::{HeldBesides, Stage, Streaming, resident};

use crate::{aloud, glyph::Icon, look};

const PART_OF_A_NAME: f32 = 0.5;
const WIDTH_OF_A_NUMBER: f32 = 72.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    card: [(HeldFor, u64); HeldFor::ALL.len()],
    reserved: u64,
    room: Room,
    besides: Option<[(HeldBesides, u64); HeldBesides::ALL.len()]>,
    streaming: Option<Streaming>,
    frames: u64,
    resident: Option<u64>,
}

struct Line {
    name: &'static str,
    bytes: u64,
    told: Cow<'static, str>,
    is_the_rest: bool,
}

const fn on_the_card(held: HeldFor) -> (&'static str, &'static str) {
    match held {
        HeldFor::Textures => (
            "Textures",
            "Pictures of models, terrains, skies and sprites",
        ),
        HeldFor::Meshes => ("Meshes", "Corners, triangles and clusters of models"),
        HeldFor::Structures => (
            "Ray tracing",
            "What rays are traced against, built from the meshes",
        ),
        HeldFor::TheFrame => (
            "Pictures of a frame",
            "What the passes write for one another, in memory they share",
        ),
        HeldFor::Apart => (
            "Kept between frames",
            "Pictures and buffers a frame hands to the next, and those that share no memory",
        ),
        HeldFor::Tables => (
            "Records",
            "Tables of the scene: what stands where, lamps and materials",
        ),
        HeldFor::HandedOver => (
            "Handed over",
            "What the processor writes for the card anew each frame",
        ),
        HeldFor::Staging => (
            "On its way",
            "What is being copied to the card, built on it or read back from it",
        ),
        HeldFor::Films => ("Films", "Pictures of videos while the card decodes them"),
    }
}

const fn on_the_processor(held: HeldBesides) -> (&'static str, &'static str) {
    match held {
        HeldBesides::Motions => ("Motions", "Skeletons and clips of models"),
        HeldBesides::Heights => (
            "Heights",
            "Heights of terrains, for solid shapes and plants",
        ),
        HeldBesides::Sounds => (
            "Sounds",
            "Sounds held whole, and what is read ahead of others",
        ),
        HeldBesides::Parts => ("Parts", "Parts of the entities of the world"),
        HeldBesides::Solids => (
            "Solid shapes",
            "Shapes bodies meet, cast from models or simple, and the bodies themselves",
        ),
        HeldBesides::Scripts => (
            "Scripts",
            "Variables that scripts keep. What is made of their text to run it is not told, and is \
             in everything else",
        ),
        HeldBesides::Interface => (
            "Interface",
            "Fonts, words laid out and letters drawn for the panels of the game",
        ),
    }
}

impl Held {
    pub fn counted(gpu: &Gpu, stage: Option<&Stage>, frames: u64) -> Self {
        Self {
            card: gpu.memory_held(),
            reserved: gpu.memory().reserved,
            room: gpu.room(),
            besides: stage.map(Stage::holds),
            streaming: stage.map(Stage::streaming),
            frames,
            resident: resident(),
        }
    }

    #[cfg(test)]
    pub fn on_the_card(&self) -> u64 {
        self.lines_of_the_card().iter().map(|line| line.bytes).sum()
    }

    #[cfg(test)]
    pub fn on_the_processor(&self) -> u64 {
        self.lines_of_the_processor()
            .iter()
            .map(|line| line.bytes)
            .sum()
    }

    #[cfg(test)]
    pub const fn resident(&self) -> Option<u64> {
        self.resident
    }

    pub fn summary(&self) -> Vec<(String, Color32)> {
        let on_the_card = format!("{} on the graphics card", Weight(self.reserved));
        let resident = self
            .resident
            .map(|bytes| format!("{} on the processor", Weight(bytes)));

        [Some(on_the_card), resident]
            .into_iter()
            .flatten()
            .map(|said| (said, look::QUIET))
            .collect()
    }

    fn said_of(&self, held: HeldFor, told: &'static str) -> Cow<'static, str> {
        let streamed = self.streaming.and_then(|streaming| match held {
            HeldFor::Textures => Some((streaming.textures, "of models and terrains")),
            HeldFor::Meshes => Some((
                streaming.shapes,
                "come in pages, counted with what rays are traced against",
            )),
            _ => None,
        });

        match streamed {
            Some((of_it, which)) if of_it.count > 0 => format!(
                "{told}\n{} {which}, {} wanted by what is seen",
                Weight(of_it.held),
                Weight(of_it.wanted)
            )
            .into(),

            _ => told.into(),
        }
    }

    fn lines_of_the_card(&self) -> Vec<Line> {
        let mut lines: Vec<Line> = self
            .card
            .iter()
            .map(|(held, bytes)| {
                let (name, told) = on_the_card(*held);

                Line {
                    name,
                    bytes: *bytes,
                    told: self.said_of(*held, told),
                    is_the_rest: false,
                }
            })
            .collect();

        let used: u64 = lines.iter().map(|line| line.bytes).sum();

        lines.push(Line {
            name: "Free in what was reserved",
            bytes: self.reserved.saturating_sub(used),
            told: "Taken from the system and holding nothing now, for what comes next".into(),
            is_the_rest: true,
        });
        lines
    }

    fn lines_of_the_processor(&self) -> Vec<Line> {
        let mut lines: Vec<Line> = self
            .besides
            .iter()
            .flatten()
            .map(|(held, bytes)| {
                let (name, told) = on_the_processor(*held);

                Line {
                    name,
                    bytes: *bytes,
                    told: told.into(),
                    is_the_rest: false,
                }
            })
            .collect();

        lines.push(Line {
            name: "Frames recorded",
            bytes: self.frames,
            told: "What this pane keeps of the frames it recorded".into(),
            is_the_rest: false,
        });

        if let Some(resident) = self.resident {
            let counted: u64 = lines.iter().map(|line| line.bytes).sum();

            lines.push(Line {
                name: "Everything else",
                bytes: resident.saturating_sub(counted),
                told: "The rest of what the system says this program has: the program itself, \
                       the driver, the editor and what nothing here counts"
                    .into(),
                is_the_rest: true,
            });
        }

        lines
    }
}

pub fn show(ui: &mut Ui, held: Option<&Held>) {
    let Some(held) = held else {
        look::nothing(
            ui,
            Icon::Gauge,
            "Nothing counted yet",
            "What the memory of the card is held for is told here",
        );
        return;
    };

    ScrollArea::vertical()
        .id_salt("memory")
        .auto_shrink(false)
        .show(ui, |ui| {
            aloud::scrolls(ui, "Memory held");
            section(
                ui,
                "Graphics card",
                &format!("{} free", Weight(held.room.spare())),
                "Memory of the card the system would still give this program",
            );
            lines(ui, held.lines_of_the_card());
            section(
                ui,
                "Processor",
                &held
                    .resident
                    .map_or_else(String::new, |bytes| Weight(bytes).to_string()),
                "Memory this program has now, as the system says",
            );
            lines(ui, held.lines_of_the_processor());
        });
}

fn section(ui: &mut Ui, name: &str, figure: &str, told: &str) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::SECTION), Sense::hover());
    let within = rect.shrink2(vec2(look::PAD, 0.0));

    look::name(ui, within, name, look::QUIET);
    look::figure(ui, within, figure, look::QUIET);
    aloud::line(ui, &response, &format!("{name}\n{figure}\n{told}"));
    response.on_hover_text(told);
}

fn lines(ui: &mut Ui, mut lines: Vec<Line>) {
    let all: u64 = lines.iter().map(|line| line.bytes).sum();
    let most = lines.iter().map(|line| line.bytes).max().unwrap_or(0);

    lines.sort_by_key(|line| (line.is_the_rest, Reverse(line.bytes)));

    for line in lines.iter().filter(|line| line.bytes > 0) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
        let within = rect.shrink2(vec2(look::PAD, 0.0));
        let name = within.with_max_x(within.left() + (within.width() * PART_OF_A_NAME).round());
        let number = within.with_min_x(within.right() - WIDTH_OF_A_NUMBER);

        let track = Rect::from_center_size(rect.center(), vec2(0.0, look::SMALL))
            .with_min_x(name.right() + look::GAP)
            .with_max_x(number.left() - look::GAP);

        look::band(ui, &response, look::Marked::Not);
        look::name(ui, name, line.name, look::TEXT);
        look::share(ui, track, line.bytes as f32 / most.max(1) as f32);
        look::figure(ui, number, &Weight(line.bytes).to_string(), look::TEXT);

        let told = format!(
            "{}\n{:.0}% of it",
            line.told,
            100.0 * line.bytes as f64 / all.max(1) as f64
        );

        aloud::line(
            ui,
            &response,
            &format!("{}\n{}\n{told}", line.name, Weight(line.bytes)),
        );
        response.on_hover_text(told);
    }
}
