use std::{
    panic,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use laurus_asset::Wanted;
use laurus_audio::Desk;
use laurus_core::span;
use laurus_platform::{
    ActionRequest, Caps, Event, Key, PadId, PadLight, Rumble, Size, WiredPad, Writing,
};
use laurus_render::{
    Area, Corner, Effort, EyeId, Glance, Gpu, Overlay, Piece, Sheets, Shows, Studio, View,
};

use crate::{
    beside::Beside,
    error::{Error, Result},
    game::{Asked, Bound, Game},
    lights::lit_as_who_plays,
    net::Net,
    reading::is_asked_of_what_is_played,
    session::{OPENS_A_SCENE, Playing},
    stage::{Begins, Folders, Looks, OpenedTo, Stage},
    waiting::Tidings,
};

const EYES_OF_GUESTS: u64 = 1 << 63;
const BITS_OF_WHAT_ONE_GUEST_SEES: u32 = 40;
const CORNERS_OF_A_PICTURE: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
const NOWHERE: Area = Area::whole(Size {
    width: 0,
    height: 0,
});
const TRIANGLES_OF_A_PICTURE: [u32; 6] = [0, 1, 2, 0, 2, 3];

#[derive(Clone, Copy)]
pub struct During<'a> {
    pub gpu: &'a Gpu,
    pub passed: Duration,
    pub spells: &'a dyn Fn(Key) -> Option<char>,
    pub caps: &'a Caps,
    pub wired: &'a [WiredPad],
    pub pads: &'a [PadId],
}

pub struct Has<'a> {
    pub events: &'a [Event],
    pub shown_in: Area,
    pub desk: Option<&'a mut Desk>,
    pub is_heard: bool,
    pub effort: Effort,
    pub one_frame_in: u32,
}

pub struct Arriving {
    stage: Option<JoinHandle<Result<Stage>>>,
    wanted: Wanted,
}

pub struct Guest {
    playing: Playing,
    number: u64,
    eye: EyeId,
    looks: Option<Beside>,
    corners: [Corner; 4],
    piece: [Piece; 1],
    pieces: Vec<Vec<Piece>>,
    sheets: Sheets,
}

fn numbered_anew() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);

    LAST.fetch_add(1, Ordering::Relaxed)
}

fn an_eye_never_opened() -> EyeId {
    EyeId(EYES_OF_GUESTS | numbered_anew())
}

fn corners_of(area: Area) -> [Corner; 4] {
    CORNERS_OF_A_PICTURE.map(|within| Corner {
        at: [
            area.at[0] as f32 + within[0] * area.size.width as f32,
            area.at[1] as f32 + within[1] * area.size.height as f32,
        ],
        within,
        colour: [1.0; 4],
    })
}

const fn picture_of(eye: EyeId, within: Area) -> Piece {
    Piece {
        first_index: 0,
        indices: TRIANGLES_OF_A_PICTURE.len() as u32,
        shows: Shows::Eye(eye),
        within,
        stands: None,
    }
}

impl Arriving {
    pub fn to(gpu: &Gpu, scene: &Path, folders: &Folders) -> Result<Self> {
        let wanted = Wanted::default();
        let heeded = wanted.clone();
        let (gpu, scene, folders) = (gpu.clone(), scene.to_owned(), folders.clone());

        let opening = move || {
            let _opens = span("open a scene");

            Stage::open_while(
                &heeded,
                &Tidings::default(),
                &gpu,
                &scene,
                &folders,
                (Game::default(), Begins::AtOnce(None)),
                OpenedTo::Edit,
            )
        };
        let stage = Builder::new()
            .name(OPENS_A_SCENE.to_owned())
            .spawn(opening)
            .map_err(|source| Error::NoThreadToReadOn { source })?;

        Ok(Self {
            stage: Some(stage),
            wanted,
        })
    }

    pub fn is_there(&self) -> bool {
        self.stage.as_ref().is_some_and(JoinHandle::is_finished)
    }

    pub fn take_the_stage(&mut self) -> Option<Result<Stage>> {
        let stage = self.stage.take()?.join();

        Some(stage.unwrap_or_else(|why| panic::resume_unwind(why)))
    }
}

impl Drop for Arriving {
    fn drop(&mut self) {
        if let Some(stage) = self.stage.take() {
            self.wanted.give_up();
            stage.join().ok();
        }
    }
}

impl Guest {
    pub fn plays(gpu: &Gpu, mut stage: Stage, host: &Stage, game: Game) -> Result<Self> {
        stage.plays_what_another_does(host, game)?;

        let view = stage.view(None)?;
        let eye = an_eye_never_opened();

        Ok(Self {
            playing: Playing::from(stage, view),
            number: numbered_anew(),
            eye,
            looks: None,
            corners: corners_of(NOWHERE),
            piece: [picture_of(eye, NOWHERE)],
            pieces: Vec::new(),
            sheets: Sheets::new(gpu),
        })
    }

    pub fn begins_anew(&mut self, host: &Stage, game: Game) -> Result<()> {
        self.eye = an_eye_never_opened();

        self.stage_mut().plays_what_another_does(host, game)
    }

    pub const fn stage(&self) -> &Stage {
        &self.playing.stage
    }

    pub const fn stage_mut(&mut self) -> &mut Stage {
        &mut self.playing.stage
    }

    pub fn net(&self) -> Option<&Net> {
        self.stage().game.world.get_resource()
    }

    pub fn net_mut(&mut self) -> Option<&mut Net> {
        self.stage_mut()
            .game
            .world
            .get_resource_mut()
            .map(bevy_ecs::world::Mut::into_inner)
    }

    pub fn goes_on(&mut self, during: During<'_>, has: Has<'_>) -> Result<()> {
        let During {
            gpu,
            passed,
            spells,
            caps,
            wired,
            pads,
        } = during;
        let Has {
            events,
            shown_in,
            desk,
            is_heard,
            effort,
            one_frame_in,
        } = has;
        let playing = &mut self.playing;

        playing.stage.pads_are_there(wired);
        playing.stage.caps_are(caps.clone());
        playing
            .stage
            .game
            .world
            .resource_mut::<Bound>()
            .0
            .have_these_pads(pads);
        playing
            .stage
            .hears_who_speaks_here(Some(events), true, passed);
        playing.plays(gpu, events, (shown_in, passed), spells);

        if playing.stage.stands_still().is_some() {
            return Ok(());
        }

        let Looks {
            view,
            steady,
            looking,
        } = playing.looks();

        if playing.cuts.is_one_to(looking, passed) {
            self.eye = an_eye_never_opened();
        }

        let looks = Beside {
            eye: self.eye,
            view,
            size: shown_in.size,
            effort,
            reveals: None,
            one_frame_in,
            rests_after: None,
        };

        playing.stage.also_shows([looks]);
        playing.stage.is_seen_by(&view, shown_in.size);
        playing.hears(desk, is_heard, (&steady, passed));
        playing.stage.lays_its_interface(shown_in, &view)?;
        self.is_laid(looks, shown_in);

        Ok(())
    }

    fn is_laid(&mut self, looks: Beside, shown_in: Area) {
        let stage = &self.playing.stage;

        self.corners = corners_of(shown_in);
        self.piece = [picture_of(looks.eye, shown_in)];
        self.pieces = stage
            .overlays()
            .map(|overlay| {
                overlay
                    .pieces
                    .iter()
                    .map(|piece| Piece {
                        shows: match piece.shows {
                            Shows::Eye(eye) => Shows::Eye(self.told_apart(eye)),
                            sheet @ Shows::Sheet(_) => sheet,
                        },
                        ..*piece
                    })
                    .collect()
            })
            .collect();
        self.looks = Some(looks);
    }

    fn told_apart(&self, eye: EyeId) -> EyeId {
        if eye == self.eye {
            return eye;
        }

        let EyeId(of_its_own) = eye;

        EyeId(of_its_own ^ ((self.number + 1) << BITS_OF_WHAT_ONE_GUEST_SEES))
    }

    pub fn view(&self) -> Option<&View> {
        self.looks.as_ref().map(|looks| &looks.view)
    }

    pub fn glances(&self, since_the_last: Duration) -> Vec<Glance<'_>> {
        let stage = &self.playing.stage;

        stage
            .glances(since_the_last)
            .into_iter()
            .map(|glance| Glance {
                eye: self.told_apart(glance.eye),
                world: Some(&stage.world),
                ..glance
            })
            .collect()
    }

    pub fn overlays(&self) -> Vec<Overlay<'_>> {
        if self.looks.is_none() {
            return Vec::new();
        }

        let picture = Overlay {
            corners: &self.corners,
            indices: &TRIANGLES_OF_A_PICTURE,
            pieces: &self.piece,
            sheets: &self.sheets,
        };
        let laid = self
            .playing
            .stage
            .overlays()
            .zip(&self.pieces)
            .map(|(overlay, pieces)| Overlay { pieces, ..overlay });

        std::iter::once(picture).chain(laid).collect()
    }

    pub fn holds_the_pointer(&self) -> bool {
        self.playing.holds_the_pointer()
    }

    pub fn rumbles(&self) -> Rumble {
        self.stage().rumbles()
    }

    pub fn feels_motion(&self) -> bool {
        self.stage().wants_motion()
    }

    pub fn lit_as(&self) -> PadLight {
        lit_as_who_plays(&self.stage().game.world)
    }

    pub fn writes_at(&mut self, shown_in: Area) -> Option<Writing> {
        self.stage_mut().writes_at(shown_in)
    }

    pub fn is_asked_aloud(&mut self, request: ActionRequest) {
        is_asked_of_what_is_played(&mut self.playing.stage, request);
    }

    pub fn hears_nothing_held(&mut self) {
        self.playing.stage.lets_the_game_go();
    }

    pub fn is_heard_no_more(&mut self, desk: Option<&mut Desk>) {
        self.playing.stage.is_heard_no_more(desk);
    }

    pub fn asked(&self) -> &Asked {
        self.stage().game.world.resource::<Asked>()
    }

    pub fn waits_for_all_it_sees(&mut self, gpu: &Gpu) -> Result<()> {
        let Some(looks) = self.looks else {
            return Ok(());
        };
        let shown_in = self.piece[0].within;
        let stage = &mut self.playing.stage;
        let mut studio = Studio::new(gpu).map_err(|source| Error::Render { source })?;

        stage.waits_for_all_in_sight_of(&looks.view, looks.size);
        stage.lays_its_whole_interface(shown_in, &looks.view)?;
        stage.brings_what_is_wanted(&mut studio, (&[looks.view], looks.size))?;
        self.is_laid(looks, shown_in);

        Ok(())
    }
}
