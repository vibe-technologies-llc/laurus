mod air;
mod alias;
mod display;
mod encoding;
mod error;
mod eye;
mod glare;
mod gpu;
mod lasting;
mod overlay;
mod painter;
mod renderer;
mod scene;
mod studio;
mod world;

pub mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders/shaders.rs"));
}

pub use laurus_vk::{Complaint, Complaints, Timed, Validation};

pub use crate::{
    display::display_for,
    error::{Error, Result},
    eye::{Effort, Eye, Shot, Traced, Turns},
    gpu::Gpu,
    overlay::{Area, Corner, Overlay, Piece, SheetId, Sheets},
    painter::Painter,
    renderer::{
        Drawn, Found, Renderer, Seen, Showing, developed_into, pattern_into, shown_into,
        waiting_into,
    },
    scene::{Cone, Exposure, Fog, Lamp, Placing, Scene, Sky, View},
    studio::{Filmed, Studio},
    world::{
        ColoursIn, Cut, Finish, Loader, Material, MaterialId, MeshId, Parcel, ParcelId,
        RoughnessIn, Shape, Texels, TextureId, Textured, World,
    },
};
