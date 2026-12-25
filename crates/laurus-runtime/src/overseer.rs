use std::{sync::Arc, time::Duration};

use glam::Vec3;
use laurus_audio::Desk;
use laurus_color::ImageDescription;
use laurus_platform::{
    ActionRequest, Caps, Cursor, Event, Framing, Key, PadId, PadLight, Rumble, Size, Steer, Trees,
    WiredPad, Writing,
};
use laurus_render::{
    Account, Area, Culled, Glance, Gpu, Overlay, Plumbs, Rays, Sounded, Spot, Timed, View,
};
use laurus_scene::Id;

use crate::{beside::Beside, error::Result, stage::Stage, telling::FrameTold};

#[derive(Clone, Debug, PartialEq)]
pub struct Pointed {
    pub id: Id,
    pub metres_ahead: f32,
    pub facing: Vec3,
    pub slot: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub size: Size,
    pub pixels: Vec<[f32; 4]>,
}

pub struct Watched<'a> {
    pub stage: &'a mut Stage,
    pub view: View,
    pub found: Option<Option<Pointed>>,
    pub met: Vec<Sounded>,
}

pub struct Around<'a> {
    pub gpu: &'a Gpu,
    pub timed: &'a [Timed],
    pub culled: Option<Culled>,
    pub rays: Option<Rays>,
    pub account: Option<&'a Account>,
    pub told: Option<FrameTold>,
    pub events: &'a [Event],
    pub size: Size,
    pub framing: Framing,
    pub points_a_pixel: f32,
    pub display: ImageDescription,
    pub passed: Duration,
    pub opens_for: Option<Duration>,
    pub spells: &'a dyn Fn(Key) -> Option<char>,
    pub caps: Caps,
    pub pasted: Option<String>,
    pub pasted_from_the_selection: Option<String>,
    pub picture_pasted: Option<Vec<u8>>,
    pub asked_aloud: Option<Vec<ActionRequest>>,
    pub wired: &'a [WiredPad],
    pub pads: &'a [PadId],
    pub desk: Option<&'a mut Desk>,
    pub watched: Option<Watched<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Another {
    pub holds_the_pointer: bool,
    pub rumbles: Rumble,
    pub feels_motion: bool,
    pub lit_as: PadLight,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Oversight {
    pub world_in: Area,
    pub heard: Vec<Event>,
    pub cursor: Cursor,
    pub lets_the_game_draw_the_pointer: bool,
    pub stands_at: Option<View>,
    pub beside: Vec<Beside>,
    pub lets_the_pointer_go: bool,
    pub plays_another: Option<Another>,
    pub asks_what_is_at: Option<[u32; 2]>,
    pub asks_what_is_met: Option<Arc<Plumbs>>,
    pub asks_for_an_account: bool,
    pub asks_for_rays: bool,
    pub asks_for_spans: bool,
    pub asks_for_a_snapshot: bool,
    pub looks_through_the_game: bool,
    pub peeks_at: Option<Spot>,
    pub copies: Option<String>,
    pub selects: Option<String>,
    pub asks_to_paste: bool,
    pub asks_to_paste_the_selection: bool,
    pub writes_at: Option<Writing>,
    pub steers: Option<Steer>,
    pub tells: Option<Trees>,
}

pub trait Overseer {
    fn oversees(&mut self, around: Around<'_>) -> Result<Oversight>;

    fn overlay(&self) -> Option<Overlay<'_>>;

    fn overlays_beneath_it(&self) -> Vec<Overlay<'_>> {
        Vec::new()
    }

    fn glances(&self, _since_the_last: Duration) -> Vec<Glance<'_>> {
        Vec::new()
    }

    fn tells_itself(&self) -> bool {
        false
    }
}

pub struct Nobody;

impl Overseer for Nobody {
    fn oversees(&mut self, around: Around<'_>) -> Result<Oversight> {
        Ok(Oversight {
            world_in: Area::whole(around.size),
            heard: around.events.to_vec(),
            cursor: Cursor::Arrow,
            lets_the_game_draw_the_pointer: true,
            stands_at: None,
            beside: Vec::new(),
            lets_the_pointer_go: false,
            plays_another: None,
            asks_what_is_at: None,
            asks_what_is_met: None,
            asks_for_an_account: false,
            asks_for_rays: false,
            asks_for_spans: false,
            asks_for_a_snapshot: false,
            looks_through_the_game: false,
            peeks_at: None,
            copies: None,
            selects: None,
            asks_to_paste: false,
            asks_to_paste_the_selection: false,
            writes_at: None,
            steers: None,
            tells: None,
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}
