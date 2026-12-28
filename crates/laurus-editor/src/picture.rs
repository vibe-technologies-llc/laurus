use std::{
    collections::VecDeque,
    mem,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use laurus_color::ImageDescription;
use laurus_platform::{
    Button, Caps, Decorations, Event, Framing, Modifiers, PadModel, Position, Press, Size, WiredPad,
};
use laurus_render::{Area, Effort, Gpu, Sounded, Spot, View};
use laurus_runtime::{
    Around, Capture, Covered, Filming, Folders, FrameTold, Game, Overseer as _, Pointed, Spent,
    Stage, Validation, Watched, captured_under, frames_told, scene_asked_for, sounded_under,
    without_a_window_beside,
};

use crate::{
    asked::{Does, Stands},
    dock::Pane,
    editor::Editor,
    error::{Error, Result},
    log::Messages,
};

const FRAMES_BEFORE_IT_SETTLES: usize = 4;
const FRAMES_PLAYED: usize = 60;
const FRAMES_PLAYED_TOGETHER: usize = 120;
const FRAMES_A_DIALOG_COMES_IN: usize = 16;
const FRAMES_A_HINT_COMES_IN: usize = 48;
const FRAMES_OF_A_PICTURE: u32 = 128;
const FRAMES_TO_TIME: u32 = 32;
const FRAMES_TO_PROFILE: u32 = 120;
const AS_PLAYED: Filming = Filming::Walking {
    metres_a_second: 0.0,
    effort: Effort::LIVE,
};
const FRAME: Duration = Duration::from_millis(16);
const STOPPED_BEFORE: Duration = Duration::from_mins(12);
const LONGEST_WAITED_FOR_PICTURES: Duration = Duration::from_secs(60);

fn place([x, y]: [u32; 2]) -> Position {
    Position {
        x: f64::from(x),
        y: f64::from(y),
    }
}

fn points_at(at: [u32; 2]) -> Event {
    Event::PointerMoved { to: place(at) }
}

fn unknown_pad((number, name): (usize, &String)) -> WiredPad {
    WiredPad {
        model: PadModel {
            vendor: u16::MAX,
            product: number as u16,
            version: 0,
        },
        name: name.clone(),
        is_known: false,
    }
}

fn points_at_the_middle(of: Area) -> Event {
    points_at([of.at[0] + of.size.width / 2, of.at[1] + of.size.height / 2])
}

fn heard_of(does: &Does) -> Vec<Vec<Event>> {
    let with = |button, press| Event::PointerButton { button, press };
    let button = |press| with(Button::Left, press);

    let (heard, settles) = match does {
        Does::Clicks(at) => (
            vec![
                vec![points_at(*at)],
                vec![button(Press::Pressed)],
                vec![button(Press::Released)],
            ],
            FRAMES_A_DIALOG_COMES_IN,
        ),

        Does::Holds(at) => (
            vec![vec![points_at(*at)], vec![button(Press::Pressed)]],
            FRAMES_BEFORE_IT_SETTLES,
        ),

        Does::Points(at) => (vec![vec![points_at(*at)]], FRAMES_A_HINT_COMES_IN),

        Does::Menus(at) => (
            vec![
                vec![points_at(*at)],
                vec![with(Button::Right, Press::Pressed)],
                vec![with(Button::Right, Press::Released)],
            ],
            FRAMES_A_DIALOG_COMES_IN,
        ),

        Does::Carries { file, at } => (
            vec![vec![
                Event::FilesOver { at: place(*at) },
                Event::FilesNamed {
                    files: vec![file.clone()],
                },
            ]],
            FRAMES_A_DIALOG_COMES_IN,
        ),

        Does::Drops { file, at } => (
            vec![vec![Event::FilesDropped {
                at: place(*at),
                files: vec![file.clone()],
            }]],
            FRAMES_BEFORE_IT_SETTLES,
        ),

        Does::Presses { held, key } => (
            vec![
                vec![
                    Event::Modified(*held),
                    Event::Key {
                        key: *key,
                        press: Press::Pressed,
                    },
                ],
                vec![
                    Event::Key {
                        key: *key,
                        press: Press::Released,
                    },
                    Event::Modified(Modifiers::default()),
                ],
            ],
            FRAMES_A_DIALOG_COMES_IN,
        ),

        Does::Types(text) => (
            vec![text.chars().map(|what| Event::Typed { what }).collect()],
            FRAMES_BEFORE_IT_SETTLES,
        ),
    };

    heard
        .into_iter()
        .chain(std::iter::repeat_n(Vec::new(), settles))
        .collect()
}

struct OnStage {
    stage: Stage,
    view: View,
    world_in: Area,
    points_at: Option<Event>,
    spent: Spent,
    peeks_at: Option<Spot>,
    told: VecDeque<FrameTold>,
    lands_on_the_ground: Option<Option<Pointed>>,
    met: Vec<Sounded>,
}

impl OnStage {
    fn opened(
        gpu: &Gpu,
        scene: &Path,
        folders: &Folders,
        pads: &[WiredPad],
        size: Size,
    ) -> laurus_runtime::Result<Self> {
        let mut stage = Stage::open_to_edit(gpu, scene, folders, Game::default())?;

        stage.pads_are_there(pads);

        let view = stage.waits_for_all_seen_from(None, size)?;

        Ok(Self {
            stage,
            view,
            world_in: Area::whole(size),
            points_at: None,
            spent: Spent::default(),
            peeks_at: None,
            told: VecDeque::new(),
            lands_on_the_ground: None,
            met: Vec::new(),
        })
    }
}

pub fn taken(
    messages: Messages,
    scene: &Path,
    ([width, height], scale): ([u32; 2], f32),
    stands: &Stands,
    into: &Path,
) -> Result<()> {
    let runtime = |source| Error::Runtime {
        source: Box::new(source),
    };
    let folders = Folders::of_this_person().map_err(runtime)?;
    let scene = &scene_asked_for(scene).map_err(runtime)?;

    let gpu = without_a_window_beside(&folders, Validation::of_this_build()).map_err(runtime)?;
    let size = Size { width, height };

    let pads: Vec<WiredPad> = stands.pads.iter().enumerate().map(unknown_pad).collect();

    let mut editor = Editor::new(messages, folders.clone());

    editor.answers_git_at_once();

    if stands.hub {
        editor = editor.recalling();
    } else {
        editor.opens(scene);
    }

    editor.shows(stands.shows);
    editor.holds_a_brush(stands.shapes);
    editor.turns_to(stands.workspace);
    editor.splits(stands.views);
    editor.brings_up(stands.pane);
    editor.speaks(stands.language);
    editor.is_voiced(stands.voices);

    let mut on = OnStage::opened(&gpu, scene, &folders, &pads, size).map_err(runtime)?;

    let brings_files = stands
        .does
        .iter()
        .any(|does| matches!(does, Does::Carries { .. } | Does::Drops { .. }));
    let is_profiled = stands.pane == Some(Pane::Profiler);
    let is_timed = matches!(stands.pane, Some(Pane::Costs | Pane::Graph));

    let taken_as = |filming, frames| Capture {
        view: None,
        size,
        frames,
        filming,
        hdr: false,
        upscalers: None,
        accounts: stands.pane == Some(Pane::Graph),
        counts_rays: stands.pane == Some(Pane::Costs),
        peeks_at: None,
        into,
    };

    let before = [
        (true, FRAMES_BEFORE_IT_SETTLES),
        (is_profiled, FRAMES_TO_PROFILE as usize),
        (stands.plays, FRAMES_PLAYED),
        (stands.joined > 0, FRAMES_PLAYED_TOGETHER),
        (
            stands.project || stands.crashed || stands.picks.is_some() || stands.finds.is_some(),
            FRAMES_A_DIALOG_COMES_IN,
        ),
    ]
    .into_iter()
    .filter_map(|(is_asked, frames)| is_asked.then_some(frames))
    .sum::<usize>();

    let mut done: VecDeque<Vec<Event>> = stands.does.iter().flat_map(heard_of).collect();

    let mut frames = before + done.len();
    let began = Instant::now();

    let mut frame = 0;

    while frame < frames || editor.is_picturing() && began.elapsed() < LONGEST_WAITED_FOR_PICTURES {
        let is_awaited = editor.is_fetching() || !editor.is_joined_by_everyone_asked();
        let holds = is_awaited && began.elapsed() < LONGEST_WAITED_FOR_PICTURES;

        if holds || frame >= frames {
            thread::sleep(FRAME);
        }

        let heard = if holds {
            Vec::new()
        } else if frame < before {
            on.points_at.clone().into_iter().collect()
        } else {
            done.pop_front().unwrap_or_default()
        };

        let overseen = editor
            .oversees(Around {
                gpu: &gpu,
                timed: &on.spent.timed,
                culled: on.spent.culled,
                rays: on.spent.rays,
                account: on.spent.account.as_ref(),
                told: on.told.pop_front(),
                events: &heard,
                size,
                framing: Framing {
                    decorations: Decorations::ByTheWindow,
                    ..Framing::default()
                },
                points_a_pixel: 1.0 / scale,
                display: ImageDescription::UNDESCRIBED,
                passed: FRAME,
                opens_for: None,
                spells: &|_| None,
                caps: Caps::default(),
                pasted: None,
                picture_pasted: None,
                pasted_from_the_selection: None,
                asked_aloud: None,
                wired: &[],
                pads: &[],
                desk: None,
                watched: Some(Watched {
                    stage: &mut on.stage,
                    view: on.view,
                    found: on.lands_on_the_ground.take(),
                    met: mem::take(&mut on.met),
                }),
            })
            .map_err(runtime)?;

        on.world_in = Some(overseen.world_in)
            .filter(|seen_in| !seen_in.is_empty())
            .unwrap_or(Area::whole(size));
        on.peeks_at = overseen.peeks_at;
        on.lands_on_the_ground =
            (brings_files && overseen.asks_what_is_at.is_some()).then_some(None);
        on.view = overseen.stands_at.unwrap_or(on.view);
        on.stage.also_shows(overseen.beside);
        on.stage.looks_from(on.view.position);
        on.stage.advance(FRAME);
        on.stage
            .lays_its_whole_interface(on.world_in, &on.view)
            .map_err(runtime)?;

        if let Some(asked) = overseen.asks_what_is_met {
            on.met.push(
                sounded_under(&gpu, &mut on.stage, on.view, on.world_in.size, &asked)
                    .map_err(runtime)?,
            );
        }

        on.points_at = stands
            .shapes
            .is_some()
            .then(|| points_at_the_middle(on.world_in));

        if let (0, Some((first, others))) = (frame, stands.selects.split_first()) {
            editor.choose(first)?;

            for word in others {
                editor.chooses_too(word)?;
            }
        }

        if let (0, Some(word)) = (frame, &stands.picks) {
            editor.picks(word)?;
        }

        if let (0, Some(file)) = (frame, &stands.script) {
            editor.opens_a_script(file)?;
        }

        if frame == 0 {
            editor.is_asked_first(stands);
            editor.looks_for(stands.finds.as_deref());

            if stands.crashed {
                editor.stopped_before(STOPPED_BEFORE)?;
            }
        }

        if frame == 1 && is_profiled {
            on.told = frames_told(
                &gpu,
                &mut on.stage,
                on.view,
                on.world_in.size,
                FRAMES_TO_PROFILE,
            )
            .map_err(runtime)?
            .into();
        }

        if frame + 2 == frames && is_timed {
            on.spent = captured_under(
                &gpu,
                &mut on.stage,
                on.view,
                &taken_as(AS_PLAYED, FRAMES_TO_TIME),
                Covered::by_nothing(on.world_in),
            )
            .map_err(runtime)?;

            if let Some(word) = &stands.peeks {
                editor.peeks(word, on.spent.account.as_ref())?;
            }
        }

        if let Some(path) = editor.take_what_to_open() {
            editor.opens(&path);
            on = OnStage::opened(&gpu, &path, &folders, &pads, size).map_err(runtime)?;

            for _ in 0..FRAMES_BEFORE_IT_SETTLES {
                done.push_front(Vec::new());
            }

            frames += FRAMES_BEFORE_IT_SETTLES;
        }

        if !holds {
            frame += 1;
        }
    }

    if let Some(recording) = &stands.recording {
        editor.writes_the_recording(recording)?;
    }

    let filming = if on.peeks_at.is_some() {
        taken_as(AS_PLAYED, FRAMES_TO_TIME)
    } else {
        taken_as(Filming::Settled, FRAMES_OF_A_PICTURE)
    };

    editor.waits_for_all_that_whoever_joined_sees(&gpu)?;

    captured_under(
        &gpu,
        &mut on.stage,
        on.view,
        &Capture {
            peeks_at: on.peeks_at,
            ..filming
        },
        Covered {
            world_in: on.world_in,
            overlays: editor
                .overlays_beneath_it()
                .into_iter()
                .chain(editor.overlay())
                .collect(),
            glances: editor.glances(Duration::MAX),
        },
    )
    .map_err(runtime)?;

    Ok(())
}
