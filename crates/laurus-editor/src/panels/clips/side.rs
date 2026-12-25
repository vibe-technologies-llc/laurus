use egui::{DragValue, Id as Salt, RichText, Role, Slider, SliderClamping, Ui};
use laurus_core::FARTHEST_ORDER_OF_A_PIECE;
use laurus_runtime::{HOW_IT_IS_ENTERED, Stage, Unworn};
use laurus_scene::{
    Began, Bend, Channel, FASTEST_PACE, LONGEST_CLIP, MOST_OF_A_WEIGHT, MadeClip, MarkOfAClip,
    Onward, SLOWEST_PACE, may_name_a_clip,
};

use super::goes_to;
use crate::{
    bench::Bench,
    clipping::{
        BENDS_KEYS, CHANGES_A_CLIP, Chosen, EASES_KEYS, MARKS_A_CLIP, SETS_KEYS, Sheet, Whose,
        changes_a_mark, eases_keys, is_added_or_not, keys_shown, moment_of, names_made_of,
        pictures_of, sets_a_key, sets_a_weight, shapes_of, swaps_a_picture, swaps_an_order,
        takes_otherwise, thousandths, value_shown, wears_at, weight_shown,
    },
    glyph::Icon,
    log::with_its_causes,
    look,
    panels::{
        canvas::side::{aside, choose, name_row, row, scrolled, title, titled, told},
        inspector::{AXES, three},
        timeline::{HANDLES_NAMED, range_of_a_handle, said_of_a_way},
    },
};

pub const MIRRORS_THE_POSE: &str = "Mirror to the other side";
const FOUND_BY_ITS_NAME: &str = "Found by its name";
const THE_MODEL_ITSELF: &str = "This model";
const FARTHEST: f64 = 1e4;
const THINNEST: f64 = 1e-3;
const FASTEST_DRAG: f64 = 0.01;
const ORDERS_A_POINT: f64 = 0.1;
const WEIGHT: &str = "Weight";
pub const ADDS_A_SHAPE: &str = "Add a shape";
const NO_SHAPE: &str = "Choose one";

const fn named(channel: Channel) -> &'static str {
    match channel {
        Channel::Turn => "Turned",
        Channel::Place => "Moved",
        Channel::Size => "Size",
    }
}

fn moment(ui: &mut Ui, label: &str, wide: f32, seconds: &mut f64, most: f64) -> bool {
    row(ui, label, wide, |ui| {
        let given = look::number(
            ui,
            ui.available_width(),
            DragValue::new(seconds)
                .speed(FASTEST_DRAG)
                .range(0.0..=most)
                .max_decimals(3)
                .suffix(" s"),
        );

        look::named_as(ui, &given, Role::SpinButton, label);
        given.changed()
    })
}

const fn limits(channel: Channel) -> [f64; 2] {
    match channel {
        Channel::Turn | Channel::Place => [-FARTHEST, FARTHEST],
        Channel::Size => [THINNEST, 1.0 / THINNEST],
    }
}

pub fn show(
    ui: &mut Ui,
    bench: &mut Bench,
    stage: &Stage,
    (sheet, shown): (&Sheet, Option<Channel>),
) {
    let Some(clip) = sheet.clip.clone() else {
        return;
    };

    scrolled(ui, "clip beside", |ui, wide| {
        if let Some(Chosen::Mark(mark)) = bench.clipping.chosen
            && let Some(held) = clip.marks.get(mark)
        {
            mark_rows(ui, bench, (mark, held), wide);
            look::rule(ui);
        } else if let Some(joint) = bench.clipping.joint.clone() {
            joint_rows(ui, bench, stage, (sheet, &clip), (&joint, wide, shown));
            look::rule(ui);
        } else if let Some(piece) = bench.clipping.piece.clone() {
            piece_rows(ui, bench, (sheet, &clip), (&piece, wide));
            look::rule(ui);
        } else if let Some(shape) = bench.clipping.shape.clone() {
            shape_rows(ui, bench, stage, (sheet, &clip), (&shape, wide));
            look::rule(ui);
        }

        clip_rows(ui, bench, stage, (sheet, &clip), wide);
    });
}

fn clip_rows(
    ui: &mut Ui,
    bench: &mut Bench,
    stage: &Stage,
    (sheet, clip): (&Sheet, &MadeClip),
    wide: f32,
) {
    title(ui, "Clip");

    if let Some(refused) = &sheet.refused {
        ui.label(
            RichText::new(with_its_causes(refused.as_ref()))
                .small()
                .color(look::WRONG),
        );
    }

    let is_taken = |name: &str| {
        name != sheet.opened.clip
            && (sheet.rig.clip_named(name).is_some()
                || bench.document.as_ref().is_some_and(|document| {
                    names_made_of(document, stage, &sheet.opened.model)
                        .iter()
                        .any(|named| named.name == name)
                }))
    };
    let given = name_row(
        ui,
        Salt::unique("clip name").with(&sheet.opened.clip),
        wide,
        &sheet.opened.clip,
        |typed| {
            if !may_name_a_clip(typed) {
                Some("A file cannot be called that".to_owned())
            } else {
                is_taken(typed).then(|| "The model has a clip of that name".to_owned())
            }
        },
    );

    if let Some(name) = given {
        bench.renames_the_clip(&name);

        return;
    }

    match &clip.origin {
        Began::Nothing { lasts } => {
            let mut lasts = *lasts;

            if moment(ui, "Lasts", wide, &mut lasts, LONGEST_CLIP) && lasts > 0.0 {
                bench.changes_the_clip_by_hand(CHANGES_A_CLIP, |clip| {
                    clip.origin = Began::Nothing { lasts };
                });
            }
        }

        Began::Clip(_) => taken_rows(ui, bench, stage, (sheet, clip), wide),
    }

    let mut joins_over = clip.joins_over;

    if moment(ui, "Loops over", wide, &mut joins_over, sheet.lasts * 0.5) {
        bench.changes_the_clip_by_hand(CHANGES_A_CLIP, |clip| clip.joins_over = joins_over);
    }

    let joints = joints_of(sheet);
    let mut travels = clip.travels.clone();

    row(ui, "Travels by", wide, |ui| {
        choose(ui, "travels", &mut travels, &joints, "Nothing");
    });

    if travels != clip.travels {
        bench.changes_the_clip(CHANGES_A_CLIP, |clip| clip.travels = travels);
    }

    adds_a_shape(ui, bench, (sheet, clip), wide);

    for gone in &sheet.unshaped {
        told(ui, "No such shape", wide, gone);
    }

    for gone in &sheet.gone {
        told(ui, "No such joint", wide, gone);
    }

    for Unworn { piece, picture } in &sheet.unworn {
        match picture {
            Some(picture) => {
                let said = format!("{picture} of {piece}");

                told(ui, "No such picture", wide, &said);
            }

            None => told(ui, "No such piece", wide, piece),
        }
    }
}

fn adds_a_shape(ui: &mut Ui, bench: &mut Bench, (sheet, clip): (&Sheet, &MadeClip), wide: f32) {
    let has_shapes = !sheet.rig.morphs.is_empty();

    if !has_shapes {
        return;
    }

    let shown = bench.clipping.shape.as_deref();
    let left: Vec<&str> = [""]
        .into_iter()
        .chain(
            shapes_of(&sheet.rig)
                .into_iter()
                .filter(|name| !clip.shapes.contains_key(*name) && shown != Some(*name)),
        )
        .collect();
    let mut picked = String::new();

    row(ui, ADDS_A_SHAPE, wide, |ui| {
        choose(ui, "adds a shape", &mut picked, &left, NO_SHAPE);
    });

    if !picked.is_empty() {
        bench.clipping.chosen = None;
        bench.clipping.stands_on(&Whose::Shape(picked));
    }
}

fn shape_rows(
    ui: &mut Ui,
    bench: &mut Bench,
    stage: &Stage,
    (sheet, clip): (&Sheet, &MadeClip),
    (shape, wide): (&str, f32),
) {
    title(ui, shape);

    let at = bench.clipping.at;
    let beneath = bench.beneath_the_keys(stage);
    let under = beneath
        .as_ref()
        .and_then(|beneath| beneath.weight(shape, at));

    let shown = weight_shown(clip, shape, at, under);
    let mut weight = shown;

    row(ui, WEIGHT, wide, |ui| {
        let slid = look::slider(
            ui,
            Slider::new(&mut weight, 0.0..=1.0)
                .clamping(SliderClamping::Never)
                .show_value(false),
        );

        look::named_as(ui, &slid, Role::Slider, WEIGHT);
    });
    row(ui, "Exactly", wide, |ui| {
        let given = look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut weight)
                .speed(FASTEST_DRAG)
                .range(-MOST_OF_A_WEIGHT..=MOST_OF_A_WEIGHT)
                .max_decimals(3),
        );

        look::named_as(ui, &given, Role::SpinButton, WEIGHT);
    });

    if weight.total_cmp(&shown).is_ne() {
        bench.changes_the_clip_by_hand(SETS_KEYS, |clip| sets_a_weight(clip, shape, at, weight));
        goes_to(bench, at);
    }

    goes_on_row(ui, bench, clip, (wide, None));

    if !clip.shapes.contains_key(shape) {
        aside(ui, "No keys yet");
    }

    if sheet.rig.morph_named(shape).is_none() {
        aside(ui, "The model has no such shape");
    }
}

fn goes_on_row(
    ui: &mut Ui,
    bench: &mut Bench,
    clip: &MadeClip,
    (wide, curved): (f32, Option<Channel>),
) {
    let Some(Chosen::Keys { whose, at }) = bench.clipping.chosen.clone() else {
        return;
    };
    let shown = curved.filter(|_| matches!(whose, Whose::Joint(_)));

    let of_the_channel = shown
        .and_then(|channel| keys_shown(clip, &whose, channel))
        .and_then(|keys| keys.iter().find(|key| thousandths(key.at) == at))
        .map(|key| key.goes);

    let Some(goes) = of_the_channel.or_else(|| moment_of(clip, &whose, at)) else {
        return;
    };

    row(ui, "Goes on", wide, |ui| {
        egui::ComboBox::from_id_salt("goes on")
            .icon(look::chevron)
            .width(ui.available_width())
            .truncate()
            .selected_text(said_of_a_way(goes))
            .show_ui(ui, |ui| {
                for way in goes.ways() {
                    if ui
                        .selectable_label(way == goes, said_of_a_way(way))
                        .clicked()
                    {
                        bench.changes_the_clip(EASES_KEYS, |clip| {
                            eases_keys(clip, &whose, at, way);
                        });
                    }
                }
            });
    });

    let Onward::Bends(bend) = goes else {
        return;
    };
    let mut handles = bend.handles();

    for (handle, label) in HANDLES_NAMED.into_iter().enumerate() {
        row(ui, label, wide, |ui| {
            let given = look::number(
                ui,
                ui.available_width(),
                DragValue::new(&mut handles[handle])
                    .speed(FASTEST_DRAG)
                    .range(range_of_a_handle(handle))
                    .max_decimals(3),
            );

            look::named_as(ui, &given, Role::SpinButton, label);
        });
    }

    let bent = Bend::held(handles);

    if bent != bend {
        bench.changes_the_clip_by_hand(BENDS_KEYS, |clip| {
            eases_keys(clip, &whose, at, Onward::Bends(bent));
        });
    }
}

fn joints_of(sheet: &Sheet) -> Vec<&str> {
    [""].into_iter()
        .chain(sheet.rig.joints.iter().map(|joint| joint.name.as_str()))
        .collect()
}

fn taken_rows(
    ui: &mut Ui,
    bench: &mut Bench,
    stage: &Stage,
    (sheet, clip): (&Sheet, &MadeClip),
    wide: f32,
) {
    let Began::Clip(taken) = &clip.origin else {
        return;
    };
    let mut changed = taken.clone();

    if !taken.file.is_empty() {
        told(ui, "Of", wide, &taken.file);
    }

    let from = if taken.file.is_empty() {
        Some(&sheet.rig)
    } else {
        stage.clips_of(&taken.file).map(|clips| clips.as_it_came())
    };
    let clips: Vec<&str> = from
        .iter()
        .flat_map(|rig| &rig.clips)
        .map(|clip| clip.name.as_str())
        .collect();

    row(ui, "From", wide, |ui| {
        choose(ui, "from clip", &mut changed.clip, &clips, THE_MODEL_ITSELF);
    });

    let whole = from
        .and_then(|rig| {
            rig.clips
                .iter()
                .find(|clip| clip.name == taken.clip)
                .map(|clip| f64::from(clip.seconds))
        })
        .unwrap_or(LONGEST_CLIP);
    let ended = taken.ends.unwrap_or(whole);
    let mut ends = ended;

    moment(ui, "Begins", wide, &mut changed.begins, ended);

    if moment(ui, "Ends", wide, &mut ends, whole) {
        changed.ends = (ends < whole).then_some(ends.max(changed.begins));
    }

    row(ui, "Pace", wide, |ui| {
        let given = look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut changed.pace)
                .speed(FASTEST_DRAG)
                .range(SLOWEST_PACE..=FASTEST_PACE)
                .max_decimals(3)
                .suffix("×"),
        );

        look::named_as(ui, &given, Role::SpinButton, "Pace");
    });
    row(ui, "Mirrored", wide, |ui| {
        look::switch(ui, &mut changed.mirrored, "Mirrored")
    });

    if changed != *taken {
        bench.changes_the_clip_by_hand(CHANGES_A_CLIP, |clip| {
            takes_otherwise(clip, |taken| *taken = changed);
        });
    }
}

fn joint_rows(
    ui: &mut Ui,
    bench: &mut Bench,
    stage: &Stage,
    (sheet, clip): (&Sheet, &MadeClip),
    (joint, wide, curved): (&str, f32, Option<Channel>),
) {
    title(ui, joint);

    let at = bench.clipping.at;
    let keyed = clip.joints.get(joint);
    let beneath = bench.beneath_the_keys(stage);
    let stance = beneath
        .as_ref()
        .and_then(|beneath| beneath.stance(joint, at));

    for channel in Channel::ALL {
        let label = named(channel);
        let shown = value_shown(clip, (joint, channel), at, stance);

        if let Some(given) = row(ui, label, wide, |ui| {
            three(ui, shown, limits(channel), (label, AXES))
        }) {
            bench.changes_the_clip_by_hand(SETS_KEYS, |clip| {
                sets_a_key(clip, (joint, channel), at, given);
            });
            goes_to(bench, at);
        }
    }

    if let Some(keyed) = keyed {
        let mut adds = keyed.adds;

        if row(ui, "Added", wide, |ui| {
            look::switch(ui, &mut adds, "Added")
                .on_hover_text(
                    "Its keys add to the clip beneath them instead of standing in its place",
                )
                .changed()
        }) {
            bench.changes_the_clip(CHANGES_A_CLIP, |clip| {
                is_added_or_not(clip, joint, adds, beneath.as_ref());
            });
        }
    }

    goes_on_row(ui, bench, clip, (wide, curved));

    if matches!(&clip.origin, Began::Clip(taken) if taken.mirrored) {
        let joints = joints_of(sheet);
        let held = clip.pairs.get(joint).cloned().unwrap_or_default();
        let mut other = held.clone();

        row(ui, "Other side", wide, |ui| {
            choose(ui, "other side", &mut other, &joints, FOUND_BY_ITS_NAME);
        });

        if other != held {
            bench.changes_the_clip(CHANGES_A_CLIP, |clip| {
                if other.is_empty() {
                    clip.pairs.remove(joint);
                } else {
                    clip.pairs.insert(joint.to_owned(), other);
                }
            });
        }
    }

    if keyed.is_none() {
        aside(ui, "No keys yet");
    }

    if ui
        .button(MIRRORS_THE_POSE)
        .on_hover_text("Key the other side as this joint and all below it stand, seen in a mirror")
        .clicked()
    {
        bench.clipping.stands = true;
        bench.mirrors_the_pose(stage);
    }
}

fn piece_rows(
    ui: &mut Ui,
    bench: &mut Bench,
    (sheet, clip): (&Sheet, &MadeClip),
    (piece, wide): (&str, f32),
) {
    title(ui, piece);

    let at = bench.clipping.at;
    let worn = wears_at(clip, &sheet.rig, piece, at);
    let mut order = worn.order;
    let mut picture = worn.picture.clone();

    let is_moved = row(ui, "Order", wide, |ui| {
        let given = look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut order)
                .speed(ORDERS_A_POINT)
                .range(-FARTHEST_ORDER_OF_A_PIECE..=FARTHEST_ORDER_OF_A_PIECE)
                .update_while_editing(false),
        );

        look::named_as(ui, &given, Role::SpinButton, "Order");
        given.changed()
    });

    if is_moved {
        bench.changes_the_clip_by_hand(SETS_KEYS, |clip| swaps_an_order(clip, piece, at, order));
        goes_to(bench, at);
    }

    let pictures = pictures_of(&sheet.rig, piece);
    let pictures: Vec<&str> = pictures.iter().map(String::as_str).collect();

    row(ui, "Shows", wide, |ui| {
        choose(ui, "shows", &mut picture, &pictures, "");
    });

    if picture != worn.picture {
        bench.changes_the_clip(SETS_KEYS, |clip| swaps_a_picture(clip, piece, at, &picture));
        goes_to(bench, at);
    }

    if !clip.pieces.contains_key(piece) {
        aside(ui, "No keys yet");
    }
}

fn mark_rows(ui: &mut Ui, bench: &mut Bench, (mark, held): (usize, &MarkOfAClip), wide: f32) {
    let removes = titled(ui, (Icon::Flag, "Mark"), "Remove mark");
    let mut changed = held.clone();

    row(ui, "Tells", wide, |ui| {
        let typed = ui.add(look::field(&mut changed.tells).desired_width(f32::INFINITY));

        look::named_as(ui, &typed, Role::TextInput, "Tells");
    });
    row(ui, "Entered", wide, |ui| {
        choose(
            ui,
            "entered",
            &mut changed.entered,
            &HOW_IT_IS_ENTERED,
            HOW_IT_IS_ENTERED[0],
        );
    });

    moment(ui, "At", wide, &mut changed.seconds, LONGEST_CLIP);
    moment(ui, "Lasts", wide, &mut changed.lasts, LONGEST_CLIP);

    if changed != *held {
        bench.changes_the_clip_by_hand(MARKS_A_CLIP, |clip| {
            changes_a_mark(clip, mark, |mark| *mark = changed);
        });
    }

    if removes {
        bench.removes_what_is_chosen_of_the_clip();
    }
}
