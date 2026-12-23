use egui::Ui;
use laurus_scene::{Id, Standing};

use super::lies;
use crate::{
    bench::Bench,
    camera::{as_a_view_of, stood_and_seen},
    glyph::Icon,
    look,
    panels::viewport::Sight,
    timing::{
        Lays, Sets, Timeline, adds_a_point, clip_of, dolly_of, fields_to_key, has, holders_of,
        lane_of,
    },
};

pub const SHOT: &str = "Shot from here";
pub const DOLLY: &str = "Dolly from here";
pub const POINT: &str = "Point of the dolly here";
pub const ACT: &str = "Act";
pub const CUE: &str = "Sound, video or music";
const NOTHING_TO_CUE: &str = "Nothing in the scene has a sound, a video or a piece of music";
pub const LINE: &str = "Line";
pub const PROMPT: &str = "Prompt";
pub const LANE: &str = "Lane";
const LANE_OF_THE_SCENE: &str = "Lane of the scene as a whole";
const METRES_BETWEEN_THE_FIRST_POINTS: f32 = 2.0;

pub enum Adds {
    Lays(Lays),
    Point { dolly: Id, stands: Standing },
}

impl Adds {
    pub fn does(self, bench: &mut Bench, timeline: &Timeline, at: f64) {
        match self {
            Self::Point { dolly, stands } => {
                let after = bench.foremost.clone();
                let added = bench
                    .document
                    .as_mut()
                    .and_then(|document| adds_a_point(document, &dolly, after.as_ref(), &stands));

                if let Some(point) = added {
                    bench.choose(&point, false);
                }
            }

            Self::Lays(what) => {
                let is_there = match &what {
                    Lays::Lane { of, sets } => bench
                        .document
                        .as_ref()
                        .and_then(|document| lane_of(document, timeline, of.as_ref(), sets)),
                    _ => None,
                };

                match is_there {
                    Some(lane) => bench.choose(&lane, false),
                    None => lies(bench, timeline, &what, at),
                }
            }
        }
    }
}

fn of_each(
    ui: &mut Ui,
    (icon, said, none): (Icon, &str, &str),
    all: Vec<(Id, String)>,
    lays: impl Fn(Id) -> Lays,
) -> Option<Adds> {
    let mut adds = None;

    look::icon_submenu(ui, icon, said, |ui| {
        look::long_menu(ui, |ui| {
            if all.is_empty() {
                ui.label(none);
            }

            for (id, name) in all {
                if ui.button(name).clicked() {
                    adds = Some(Adds::Lays(lays(id)));
                }
            }
        });
    });

    adds
}

fn lanes(
    ui: &mut Ui,
    said: &str,
    fields: Vec<(String, Vec<&'static str>)>,
    of: Option<&Id>,
) -> Option<Adds> {
    let mut adds = None;

    look::icon_submenu(ui, Icon::Key, said, |ui| {
        look::long_menu(ui, |ui| {
            if fields.is_empty() {
                ui.label("Select what it moves first");
            }

            for (part, fields) in fields {
                for field in fields {
                    let sets = Sets {
                        part: part.clone(),
                        field: field.to_owned(),
                    };

                    if ui.button(sets.to_string()).clicked() {
                        adds = Some(Adds::Lays(Lays::Lane {
                            of: of.cloned(),
                            sets,
                        }));
                    }
                }
            }
        });
    });

    adds
}

pub fn adds(
    ui: &mut Ui,
    bench: &Bench,
    timeline: &Timeline,
    sight: Option<&Sight<'_>>,
) -> Option<Adds> {
    let document = bench.document.as_ref()?;
    let mut adds = None;

    if let Some((stands, seen)) =
        sight.map(|sight| stood_and_seen(&as_a_view_of(sight.stage, &sight.view)))
    {
        if ui.button((Icon::Camera.atom(), SHOT)).clicked() {
            adds = Some(Adds::Lays(Lays::Shot(stands, seen)));
        }

        if ui.button((Icon::Dolly.atom(), DOLLY)).clicked() {
            let ahead = -stands.turned.z_axis * METRES_BETWEEN_THE_FIRST_POINTS;
            let next = Standing {
                at: stands.at + ahead.as_dvec3(),
                ..stands
            };

            adds = Some(Adds::Lays(Lays::Dolly(vec![stands, next])));
        }

        if let Some(dolly) = bench
            .foremost
            .as_ref()
            .and_then(|foremost| dolly_of(document, foremost))
            && ui.button((Icon::Dolly.atom(), POINT)).clicked()
        {
            adds = Some(Adds::Point { dolly, stands });
        }

        ui.separator();
    }

    let figures = holders_of(document, &["motion"]);
    let heard = holders_of(document, &["sound", "video", "music"]);

    let acts = of_each(
        ui,
        (Icon::Motion, ACT, "Nothing in the scene has motion"),
        figures,
        |of| Lays::Act {
            clip: clip_of(document, &of),
            of,
        },
    );
    let cues = of_each(ui, (Icon::Sound, CUE, NOTHING_TO_CUE), heard, |of| {
        Lays::Cue { of }
    });

    adds = adds.or(acts).or(cues);

    for (icon, said, lays) in [
        (Icon::Words, LINE, Lays::Line),
        (Icon::Messages, PROMPT, Lays::Prompt),
    ] {
        if ui.button((icon.atom(), said)).clicked() {
            adds = Some(Adds::Lays(lays));
        }
    }

    let moved = bench
        .foremost
        .as_ref()
        .filter(|id| **id != timeline.cutscene && !has(document, id, "lane"));
    let fields = moved
        .and_then(|id| document.scene().entities.get(id))
        .map(|written| fields_to_key(document, &written.parts))
        .unwrap_or_default();
    let of_the_scene = fields_to_key(document, &document.scene().whole);

    adds.or_else(|| lanes(ui, LANE, fields, moved)).or_else(|| {
        (!of_the_scene.is_empty())
            .then(|| lanes(ui, LANE_OF_THE_SCENE, of_the_scene, None))
            .flatten()
    })
}
