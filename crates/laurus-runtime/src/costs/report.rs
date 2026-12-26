use std::{fmt, path::Path, time::Duration};

use laurus_asset::write_whole;
use laurus_platform::Size;
use laurus_render::{Gpu, Lit, Weight};
use laurus_script::{MOST_OPERATIONS, is_near_budget, ran_out_of_budget, share_of_budget};
use serde_json::{Map, Value, json};

use super::{
    census::Census,
    reckoning::{Costs, FRAMES_LEFT_OUT, Listed, ScriptsListed},
};
use crate::{
    error::{Error, Result},
    stage::Stage,
};

const PROFILE: &str = env!("PROFILE_IT_IS_BUILT_WITH");
const QUICK: &str = "quick";
const NO_CARD_SAID: &str =
    "there is no graphics card, so there are no passes of the card; steps and scripts are timed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Shipped,
    Quick,
    Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Played,
    Captured,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuredOn {
    pub frames: Drawn,
    pub size: Option<Size>,
    pub lighting: Option<Lit>,
    pub card: Option<String>,
    pub build: Build,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub on: MeasuredOn,
    pub costs: Costs,
    pub census: Census,
}

impl Build {
    pub fn of_this() -> Self {
        if cfg!(debug_assertions) {
            Self::Debug
        } else if PROFILE == QUICK {
            Self::Quick
        } else {
            Self::Shipped
        }
    }

    pub const fn said(self) -> Option<&'static str> {
        match self {
            Self::Shipped => None,

            Self::Quick => {
                Some("a quick build: these are not the numbers of a game that is shipped")
            }

            Self::Debug => {
                Some("a debug build: these are not the numbers of a game that is shipped")
            }
        }
    }
}

impl MeasuredOn {
    pub fn of_a_stage(gpu: &Gpu, stage: &Stage, size: Size, frames: Drawn) -> Self {
        Self {
            size: Some(size),
            lighting: Some(stage.lit()),
            card: Some(gpu.description().name.clone()),
            ..Self::alone(frames)
        }
    }

    pub fn alone(frames: Drawn) -> Self {
        Self {
            frames,
            size: None,
            lighting: None,
            card: None,
            build: Build::of_this(),
        }
    }
}

const fn said_of_frames(frames: Drawn) -> &'static str {
    match frames {
        Drawn::Played => "frames of the scene as played",
        Drawn::Captured => "frames a capture draws, not those of a game as played",
    }
}

const fn lighting_of(lit: Lit) -> &'static str {
    match lit {
        Lit::Traced => "traced",
        Lit::Rasterized => "rasterized",
    }
}

fn left_out_said() -> String {
    format!(
        "the first {FRAMES_LEFT_OUT} frames are left out, while what is loaded comes in and the engine's tables fill"
    )
}

fn milliseconds(of: Duration) -> f64 {
    (of.as_secs_f64() * 1e6).round() / 1e3
}

fn listed(listed: &Listed, has_of: bool) -> Value {
    let rows: Vec<Value> = listed
        .named
        .iter()
        .map(|one| {
            let mut told = Map::new();

            if has_of {
                told.insert("thread".to_owned(), json!(one.of));
            }

            told.insert("name".to_owned(), json!(one.name));
            told.insert("median".to_owned(), json!(milliseconds(one.median)));
            told.insert("worst".to_owned(), json!(milliseconds(one.worst)));
            told.insert("frames".to_owned(), json!(one.frames));
            Value::Object(told)
        })
        .collect();

    let mut told = json!({ "named": rows });

    if let Some(rest) = listed.rest {
        told["rest"] = json!({
            "names": rest.names,
            "median": milliseconds(rest.median),
            "worst": milliseconds(rest.worst),
        });
    }

    told
}

fn thousandths(share: f64) -> f64 {
    (share * 1e3).round() / 1e3
}

fn scripts_json(scripts: &ScriptsListed) -> Value {
    let rows: Vec<Value> = scripts
        .named
        .iter()
        .map(|one| {
            let mut told = Map::new();

            told.insert("file".to_owned(), json!(one.file));
            told.insert("hook".to_owned(), json!(one.hook.name()));
            told.insert("median".to_owned(), json!(milliseconds(one.median)));
            told.insert("worst".to_owned(), json!(milliseconds(one.worst)));
            told.insert(
                "longest_call".to_owned(),
                json!(milliseconds(one.longest_call)),
            );
            told.insert("calls".to_owned(), json!(one.calls));

            if let Some(operations) = one.operations {
                told.insert("operations".to_owned(), json!(operations));
            }

            if let Some(most) = one.most_operations {
                told.insert("most_operations".to_owned(), json!(most));
                told.insert(
                    "share_of_budget".to_owned(),
                    json!(thousandths(share_of_budget(most))),
                );
                told.insert("near_budget".to_owned(), json!(is_near_budget(most)));
                told.insert(
                    "ran_out_of_budget".to_owned(),
                    json!(ran_out_of_budget(most)),
                );
            }

            if let Some(entity) = &one.worst_entity {
                told.insert("worst_entity".to_owned(), json!(entity.as_str()));
            }

            told.insert("frames".to_owned(), json!(one.frames));
            Value::Object(told)
        })
        .collect();

    let mut told = json!({
        "budget_operations": MOST_OPERATIONS,
        "named": rows,
    });

    if let Some(rest) = scripts.rest {
        let mut other = Map::new();

        other.insert("kinds".to_owned(), json!(rest.kinds));
        other.insert("median".to_owned(), json!(milliseconds(rest.median)));
        other.insert("worst".to_owned(), json!(milliseconds(rest.worst)));
        other.insert("calls".to_owned(), json!(rest.calls));

        if let Some(operations) = rest.operations {
            other.insert("operations".to_owned(), json!(operations));
        }

        if let Some(most) = rest.most_operations {
            other.insert("most_operations".to_owned(), json!(most));
        }

        told["rest"] = Value::Object(other);
    }

    told
}

fn memory(all: &[(&'static str, u64)]) -> Value {
    all.iter()
        .filter(|(_, bytes)| *bytes > 0)
        .map(|(held, bytes)| json!({ "held_for": held, "bytes": bytes }))
        .collect()
}

impl Report {
    pub fn as_json(&self) -> Value {
        let Self { on, costs, census } = self;
        let mut measured_on = json!({ "frames": said_of_frames(on.frames) });

        if let Some(size) = on.size {
            measured_on["pixels"] = json!([size.width, size.height]);
        }

        if let Some(lit) = on.lighting {
            measured_on["lighting"] = json!(lighting_of(lit));
        }

        if let Some(card) = &on.card {
            measured_on["card"] = json!(card);
        }

        if let Some(build) = on.build.said() {
            measured_on["build"] = json!(build);
        }

        let mut there_is = json!({
            "entities": census.entities,
            "lamps": census.lamps,
            "bodies": census.bodies,
            "walkers": census.walkers,
            "walkers_that_find_ways": census.walkers_that_find_ways,
            "sounds": census.sounds,
            "particle_parts": census.particle_parts,
        });

        if let Some(drawn) = census.drawn {
            there_is["things_in_the_picture"] = json!(drawn.things_stood);
            there_is["emitters_drawn"] = json!(drawn.emitters_drawn);
            there_is["particles_drawn"] = json!(drawn.particles_drawn);

            if let Some(things) = drawn.things_drawn {
                there_is["things_drawn"] = json!(things);
            }

            if let Some(triangles) = drawn.cluster_triangles_drawn {
                there_is["triangles_drawn_of_meshes_in_clusters"] = json!(triangles);
            }
        }

        if let Some(held) = census.held {
            there_is["meshes_held"] = json!(held.meshes);
            there_is["triangles_held"] = json!(held.triangles);
            there_is["materials_held"] = json!(held.materials);
        }

        let mut told = json!({
            "measured_on": measured_on,
            "frames_counted": costs.frames,
            "frames_left_out": costs.left_out,
            "rule": left_out_said(),
            "frame_milliseconds": {
                "median": milliseconds(costs.length.median),
                "95th": milliseconds(costs.length.high),
                "worst": milliseconds(costs.length.worst),
            },
            "milliseconds_by_thread": listed(&costs.work, true),
            "milliseconds_waited_by_thread": listed(&costs.waits, true),
            "there_is": there_is,
            "memory_bytes": {
                "processor": memory(&census.processor_memory),
            },
        });

        if costs.frames_the_card_measured > 0 {
            told["milliseconds_by_pass"] = listed(&costs.passes, false);
            told["frames_the_card_measured"] = json!(costs.frames_the_card_measured);
        }

        if !costs.scripts.is_empty() {
            told["scripts"] = scripts_json(&costs.scripts);
        }

        if on.card.is_none() {
            told["no_card"] = json!(NO_CARD_SAID);
        }

        if costs.spans_missed > 0 {
            told["spans_missed"] = json!(costs.spans_missed);
        }

        if !census.card_memory.is_empty() {
            told["memory_bytes"]["card"] = memory(&census.card_memory);
        }

        if let Some(resident) = census.resident {
            told["memory_bytes"]["resident"] = json!(resident);
        }

        told
    }

    pub fn writes(&self, into: &Path) -> Result<()> {
        let text = format!("{:#}\n", self.as_json());

        write_whole(into, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
    }
}

fn rows(formatter: &mut fmt::Formatter<'_>, title: &str, listed: &Listed) -> fmt::Result {
    if listed.named.is_empty() {
        return Ok(());
    }

    writeln!(
        formatter,
        "{title:<48} {:>10} {:>10}",
        "median ms", "worst ms"
    )?;

    for one in &listed.named {
        let named = if one.of.is_empty() {
            one.name.to_owned()
        } else {
            format!("{}: {}", one.of, one.name)
        };

        writeln!(
            formatter,
            "  {named:<46} {:>10.3} {:>10.3}",
            milliseconds(one.median),
            milliseconds(one.worst)
        )?;
    }

    if let Some(rest) = listed.rest {
        writeln!(
            formatter,
            "  {:<46} {:>10.3} {:>10.3}",
            format!("{} others together", rest.names),
            milliseconds(rest.median),
            milliseconds(rest.worst)
        )?;
    }

    Ok(())
}

fn budget_text(most_operations: u64) -> String {
    let percent = (share_of_budget(most_operations) * 100.0).round() as u32;

    if ran_out_of_budget(most_operations) {
        format!("{percent}% over")
    } else if is_near_budget(most_operations) {
        format!("{percent}% near")
    } else {
        format!("{percent}%")
    }
}

fn script_rows(formatter: &mut fmt::Formatter<'_>, scripts: &ScriptsListed) -> fmt::Result {
    if scripts.is_empty() {
        return Ok(());
    }

    writeln!(
        formatter,
        "{:<48} {:>10} {:>10} {:>8} {:>10} {:>10}",
        "scripts", "median ms", "worst ms", "calls", "most ops", "budget"
    )?;

    for one in &scripts.named {
        let named = format!("{} {}", one.file, one.hook.name());
        let most = one
            .most_operations
            .map_or_else(|| "-".to_owned(), |ops| ops.to_string());
        let budget = one
            .most_operations
            .map_or_else(|| "-".to_owned(), budget_text);

        write!(
            formatter,
            "  {named:<46} {:>10.3} {:>10.3} {:>8} {:>10} {:>10}",
            milliseconds(one.median),
            milliseconds(one.worst),
            one.calls,
            most,
            budget
        )?;

        if let Some(entity) = &one.worst_entity {
            write!(formatter, "  {entity}")?;
        }

        writeln!(formatter)?;
    }

    if let Some(rest) = scripts.rest {
        let most = rest
            .most_operations
            .map_or_else(|| "-".to_owned(), |ops| ops.to_string());
        let budget = rest
            .most_operations
            .map_or_else(|| "-".to_owned(), budget_text);

        writeln!(
            formatter,
            "  {:<46} {:>10.3} {:>10.3} {:>8} {:>10} {:>10}",
            format!("{} others together", rest.kinds),
            milliseconds(rest.median),
            milliseconds(rest.worst),
            rest.calls,
            most,
            budget
        )?;
    }

    Ok(())
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { on, costs, census } = self;

        write!(formatter, "{}", said_of_frames(on.frames))?;

        if let Some(size) = on.size {
            write!(formatter, ", {}x{}", size.width, size.height)?;
        }

        if let Some(lit) = on.lighting {
            write!(formatter, ", {}", lighting_of(lit))?;
        }

        if let Some(card) = &on.card {
            write!(formatter, ", on {card}")?;
        }

        writeln!(formatter)?;

        if let Some(build) = on.build.said() {
            writeln!(formatter, "{build}")?;
        }

        if on.card.is_none() {
            writeln!(formatter, "{NO_CARD_SAID}")?;
        }

        writeln!(
            formatter,
            "{} frames counted; {}",
            costs.frames,
            left_out_said()
        )?;
        writeln!(
            formatter,
            "a frame: {:.3} ms median, {:.3} ms 95th, {:.3} ms worst",
            milliseconds(costs.length.median),
            milliseconds(costs.length.high),
            milliseconds(costs.length.worst)
        )?;
        rows(formatter, "work", &costs.work)?;
        rows(formatter, "waits", &costs.waits)?;
        rows(formatter, "passes of the card", &costs.passes)?;
        script_rows(formatter, &costs.scripts)?;

        if costs.spans_missed > 0 {
            writeln!(formatter, "{} spans were not recorded", costs.spans_missed)?;
        }

        writeln!(
            formatter,
            "{} entities, {} lamps, {} bodies, {} walkers ({} that find ways), {} sounds, {} of particles",
            census.entities,
            census.lamps,
            census.bodies,
            census.walkers,
            census.walkers_that_find_ways,
            census.sounds,
            census.particle_parts
        )?;

        if let Some(drawn) = census.drawn {
            write!(formatter, "{} things in the picture", drawn.things_stood)?;

            if let Some(things) = drawn.things_drawn {
                write!(formatter, ", {things} drawn")?;
            }

            if let Some(triangles) = drawn.cluster_triangles_drawn {
                write!(
                    formatter,
                    ", {triangles} triangles drawn of meshes in clusters"
                )?;
            }

            writeln!(
                formatter,
                ", {} particles of {} emitters",
                drawn.particles_drawn, drawn.emitters_drawn
            )?;
        }

        if let Some(held) = census.held {
            writeln!(
                formatter,
                "{} meshes of {} triangles and {} materials held",
                held.meshes, held.triangles, held.materials
            )?;
        }

        for (title, all) in [
            ("on the card", &census.card_memory),
            ("on the processor", &census.processor_memory),
        ] {
            let said: Vec<String> = all
                .iter()
                .filter(|(_, bytes)| *bytes > 0)
                .map(|(held, bytes)| format!("{held} {}", Weight(*bytes)))
                .collect();

            if !said.is_empty() {
                writeln!(formatter, "memory {title}: {}", said.join(", "))?;
            }
        }

        if let Some(resident) = census.resident {
            writeln!(formatter, "resident: {}", Weight(resident))?;
        }

        Ok(())
    }
}
