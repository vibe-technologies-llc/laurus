#![cfg(target_os = "linux")]

mod abreast;
mod along;
mod beginnings;
mod breaking;
mod cables;
mod cards;
mod climbing;
mod cloths;
mod clusters;
mod coding;
mod company;
mod cooking;
mod court;
mod cutscenes;
mod decals;
mod decoding;
mod editing;
mod exporting;
mod eyes;
mod facing;
mod films;
mod generating;
mod graded;
mod handing_on;
mod heard_shown;
mod holes;
#[expect(dead_code)]
#[path = "../../laurus-wayland/tests/hosted.rs"]
mod hosted;
mod joints;
mod judged;
mod landings;
mod lensed;
mod made_clips;
mod many;
mod murk;
#[path = "../../laurus-wayland/tests/narrowed.rs"]
mod narrowed;
mod noding;
mod own_tools;
mod pacing;
mod packs;
mod parallax;
mod parkour;
mod particles;
mod patches;
mod patterned;
mod presenting;
mod pressing;
mod project_tables;
mod reaching;
mod recording;
mod regions;
mod rehearsing;
mod resting;
mod rooms;
mod saving;
mod scripting;
mod seeing_out;
mod shapes;
mod shaping;
mod sharing;
mod sharpening;
mod shooting;
mod sketching;
mod skies;
mod sprites;
mod staging;
mod standing;
mod starting;
mod stories;
mod street;
mod strewn;
mod tagged;
mod taskbar;
mod telling;
mod terrains;
mod tinted;
mod together;
mod turning;
mod undrawn;
mod uses;
mod varying;
mod waiting;
mod walking;
mod water;
mod wearing;
mod yard;

pub const GPU: &str = "LAURUS_GPU";

const SKIPPED: &str = "skip";

pub fn gpu_is_skipped() -> bool {
    std::env::var(GPU).as_deref() == Ok(SKIPPED)
}
