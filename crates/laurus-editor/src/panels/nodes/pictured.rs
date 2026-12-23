use std::{
    cell::RefCell,
    collections::BTreeMap,
    f32::consts::{PI, TAU},
    slice,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread::Builder,
    time::SystemTime,
};

use egui::{Color32, ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use glam::{Vec2, Vec3};
use laurus_asset::{Picture, decoded, files, shown_in_srgb};
use laurus_core::span;
use laurus_runtime::{Roots, SharedValues, as_shared_in};
use laurus_scene::{
    Id, Value,
    nodes::{Carries, FILE, HOLDS, Lent, Met, Node, Nodes, Seen, Sort, VALUE, Wire, seen_by_hand},
};

use crate::panels::packs::shrunk;

const PICTURES_NODES: &str = "laurus-nodes";
const ACROSS: usize = 64;
const MOST_TEXELS_OF_A_LENT_PICTURE: u32 = 128;
const MOST_BYTES_OF_A_LENT_PICTURE: u64 = 1 << 26;
const MOST_LENT: usize = 64;
const MOST_ENLARGED: f32 = 1.2;
const RADIUS: f32 = 0.96;
const EYE_STANDS_AT: f32 = 4.0;
const SECONDS_SHOWN: f32 = 1.0;
const SQUARES_OF_AN_EXAMPLE: f32 = 4.0;
const HOLDS_A_COLOUR: &str = "colour";
const HOLDS_A_RELIEF: &str = "relief";
const HOLDS_A_FINISH: &str = "finish";
const THE_EXAMPLE: &str = "it";

const A_COLOUR_SHARED: [f64; 3] = [0.03, 0.36, 0.42];
const EXAMPLES: &str = include_str!("examples.toml");

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    of: Of,
    nodes: Nodes,
    within: Vec<Id>,
    roots: Option<Roots>,
    shared: SharedValues,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Of {
    TheGraph { file: String },
    TheSorts,
}

type Images = BTreeMap<Id, ColorImage>;

struct Came {
    asked: Asked,
    images: Images,
}

struct Thread {
    asks: Sender<Asked>,
    came: Receiver<Came>,
}

#[derive(Default)]
struct Shown {
    of: Option<Asked>,
    textures: BTreeMap<Id, [TextureHandle; 2]>,
}

#[derive(Default)]
pub struct Pictures {
    thread: Option<Thread>,
    has_failed: bool,
    graph: Shown,
    asked_for_the_graph: Option<Asked>,
    sorts: Shown,
    has_asked_for_the_sorts: bool,
}

struct Kept {
    written: Option<SystemTime>,
    picture: Option<Arc<Picture>>,
}

struct FromTheProject<'a> {
    roots: Option<&'a Roots>,
    lies_in: &'a str,
    shared: &'a SharedValues,
    kept: &'a RefCell<BTreeMap<(String, bool), Kept>>,
}

impl FromTheProject<'_> {
    fn picture(&self, file: &str, is_a_colour: bool) -> Option<Arc<Picture>> {
        let path = self.roots?.found(file).ok()?;
        let written = files::when_written(&path);
        let mut kept = self.kept.borrow_mut();
        let key = (file.to_owned(), is_a_colour);

        if let Some(known) = kept.get(&key)
            && known.written == written
        {
            return known.picture.clone();
        }

        if kept.len() >= MOST_LENT {
            kept.clear();
        }

        let read = || {
            if files::bytes_of(&path).ok()? > MOST_BYTES_OF_A_LENT_PICTURE {
                return None;
            }

            let bytes = files::read(&path).ok()?;
            let picture = if is_a_colour {
                shown_in_srgb(&bytes)
            } else {
                decoded(&bytes)
            }
            .ok()?;
            let small = shrunk(&picture, MOST_TEXELS_OF_A_LENT_PICTURE);
            let [width, height] = small.resolution().map(|side| side as u32);

            Some(Arc::new(Picture {
                width,
                height,
                pixels: small
                    .pixels()
                    .iter()
                    .map(Color32::to_srgba_unmultiplied)
                    .collect(),
            }))
        };
        let picture = read();

        kept.insert(
            key,
            Kept {
                written,
                picture: picture.clone(),
            },
        );

        picture
    }
}

fn to_linear(part: f32) -> f32 {
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

fn to_shown(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);

    if part <= 0.003_130_8 {
        part * 12.92
    } else {
        1.055 * part.powf(1.0 / 2.4) - 0.055
    }
}

fn example_of_a_picture(holds: &str, at: Vec2) -> Seen {
    let square = (at * SQUARES_OF_AN_EXAMPLE).floor();
    let is_light = (square.x + square.y).rem_euclid(2.0) < 1.0;
    let within = (at * SQUARES_OF_AN_EXAMPLE).fract() - 0.5;

    match holds {
        HOLDS_A_RELIEF => [0.5 + within.x * 0.7, 0.5 - within.y * 0.7, 0.85, 1.0],
        HOLDS_A_FINISH => [1.0, if is_light { 0.8 } else { 0.3 }, 0.0, 1.0],
        HOLDS_A_COLOUR if is_light => [0.62, 0.34, 0.13, 1.0],
        HOLDS_A_COLOUR => [0.07, 0.17, 0.3, 1.0],
        _ if is_light => [0.7, 0.7, 0.7, 1.0],
        _ => [0.1, 0.1, 0.1, 1.0],
    }
}

impl Lent for FromTheProject<'_> {
    fn shared(&self, name: &str) -> Option<Value> {
        if self.roots.is_none() {
            return Some(Value::Three(A_COLOUR_SHARED));
        }

        let named = as_shared_in(self.lies_in, name);

        Some(self.shared.get(&named)?.is.usual())
    }

    fn read(&self, node: &Node, at: Vec2) -> Option<Seen> {
        let [file, holds] = [FILE, HOLDS].map(|name| node.text(name));

        if self.roots.is_none() {
            return Some(example_of_a_picture(&holds, at));
        }

        let is_a_colour = holds == HOLDS_A_COLOUR;
        let picture = self.picture(&file, is_a_colour)?;
        let at = at - at.floor();

        let across = ((at.x * picture.width as f32) as u32).min(picture.width.checked_sub(1)?);
        let down = ((at.y * picture.height as f32) as u32).min(picture.height.checked_sub(1)?);

        let texel = picture.pixels[(down * picture.width + across) as usize];
        let [red, green, blue, alpha] = texel.map(|part| f32::from(part) / 255.0);

        Some(if is_a_colour {
            [to_linear(red), to_linear(green), to_linear(blue), alpha]
        } else {
            [red, green, blue, alpha]
        })
    }
}

fn met_on_a_square(across: usize, down: usize) -> Met {
    let step = 1.0 / ACROSS as f32;
    let spot = Vec2::new(across as f32 + 0.5, down as f32 + 0.5) * step;
    let own = Vec3::new(spot.x - 0.5, 0.5 - spot.y, 0.0);

    Met {
        spot,
        own,
        world: own,
        normal: Vec3::Z,
        from_the_eye: own - Vec3::Z * EYE_STANDS_AT,
        tangent: Vec3::X,
        bitangent: Vec3::Y,
        tint: [1.0; 4],
        seconds: SECONDS_SHOWN,
        thing: 0,
        across: step,
        steps: [
            (Vec3::X * step, Vec2::X * step),
            (Vec3::NEG_Y * step, Vec2::Y * step),
        ],
    }
}

fn met_on_a_ball(across: usize, down: usize) -> Option<Met> {
    let step = 1.0 / ACROSS as f32;
    let seen = Vec2::new(
        (across as f32 + 0.5) * 2.0 * step - 1.0,
        1.0 - (down as f32 + 0.5) * 2.0 * step,
    ) / RADIUS;
    let normal = seen.extend((1.0 - seen.length_squared()).max(0.0).sqrt());

    if seen.length_squared() >= 1.0 {
        return None;
    }

    let own = normal * 0.5;
    let around = normal.x.atan2(normal.z);
    let tangent = Vec3::new(around.cos(), 0.0, -around.sin());

    Some(Met {
        spot: Vec2::new(
            (around / TAU + 0.5) * 2.0,
            normal.y.clamp(-1.0, 1.0).acos() / PI,
        ),
        own,
        world: own,
        normal,
        from_the_eye: own - Vec3::Z * EYE_STANDS_AT,
        tangent,
        bitangent: normal.cross(tangent).normalize_or(Vec3::Y),
        tint: [1.0; 4],
        seconds: SECONDS_SHOWN,
        thing: 0,
        across: step,
        steps: [
            (Vec3::X * step, Vec2::X * step),
            (Vec3::NEG_Y * step, Vec2::Y * step),
        ],
    })
}

fn is_a_way(node: &Node, wire: &Wire) -> bool {
    let is_the_normal = wire.gives.as_deref() == Some("normal");

    match node.is {
        Sort::Relief => true,
        Sort::Picture => node.text(HOLDS) == HOLDS_A_RELIEF,
        _ => is_the_normal,
    }
}

fn laid_from_three_sides([repeats, ..]: Seen, met: &Met) -> Color32 {
    let faces = met.normal.abs();
    let at = met.own * repeats;

    let laid = if faces.y >= faces.x.max(faces.z) {
        [at.x, at.z]
    } else if faces.x >= faces.z {
        [at.z, at.y]
    } else {
        [at.x, at.y]
    };

    shown_as([laid[0], laid[1], 0.0, 0.0], Carries::Spot, false)
}

fn shown_as(seen: Seen, gives: Carries, is_a_way: bool) -> Color32 {
    let [x, y, z, _] = seen;
    let as_light = |lanes: [f32; 3]| lanes.map(to_shown);
    let round_and_round = |lanes: [f32; 3]| lanes.map(|lane| lane.rem_euclid(1.0));

    let lanes = match gives {
        Carries::Number | Carries::Switch => as_light([x; 3]),
        Carries::Colour | Carries::Surface | Carries::Picture => as_light([x, y, z]),
        Carries::Three if is_a_way => [x, y, z].map(|lane| lane * 0.5 + 0.5),
        Carries::Two | Carries::Spot => round_and_round([x, y, 0.0]),
        Carries::Three | Carries::Sides => round_and_round([x, y, z]),

        Carries::Births
        | Carries::Motion
        | Carries::Look
        | Carries::Strikes
        | Carries::Particles => [0.0; 3],
    };
    let [red, green, blue] = lanes.map(|lane| (lane.clamp(0.0, 1.0) * 255.0).round() as u8);

    Color32::from_rgb(red, green, blue)
}

fn wire_shown_of(id: &Id, node: &Node) -> Option<Wire> {
    match node.is {
        Sort::End => node.wire("surface").cloned(),
        Sort::Gives => node.wire(VALUE).cloned(),
        _ => Some(Wire::first_of(id.clone())),
    }
}

fn picture_of(
    (nodes, within): (&Nodes, &[Id]),
    (id, node): (&Id, &Node),
    lent: &FromTheProject<'_>,
) -> Option<ColorImage> {
    let wire = wire_shown_of(id, node)?;
    let here = nodes.at(within)?;

    let from = here.get(&wire.from)?;
    let is_on_a_ball = here.goes_by_the_shape(&wire);
    let is_a_way = is_a_way(from, &wire);

    let at = |place: usize| (place % ACROSS, place / ACROSS);
    let places = ACROSS * ACROSS;

    let met: Vec<Option<Met>> = (0..places)
        .map(at)
        .map(|(across, down)| {
            if is_on_a_ball {
                met_on_a_ball(across, down)
            } else {
                Some(met_on_a_square(across, down))
            }
        })
        .collect();
    let (seen, gives) = seen_by_hand(
        nodes,
        (within, &wire),
        met.iter().flatten().copied().collect(),
        lent,
    )
    .ok()?;

    let mut seen = seen.into_iter();
    let pixels = met
        .iter()
        .map(
            |met| match met.as_ref().and_then(|met| Some((met, seen.next()?))) {
                Some((met, seen)) if gives == Carries::Sides => laid_from_three_sides(seen, met),
                Some((_, seen)) => shown_as(seen, gives, is_a_way),
                None => Color32::TRANSPARENT,
            },
        )
        .collect();

    Some(ColorImage::new([ACROSS, ACROSS], pixels))
}

fn pictures(asked: &Receiver<Asked>, tells: &Sender<Came>) {
    let kept = RefCell::new(BTreeMap::new());

    while let Ok(first) = asked.recv() {
        let mut waiting = vec![first];

        for next in asked.try_iter() {
            waiting.retain(|before| before.of != next.of);
            waiting.push(next);
        }

        for asked in waiting {
            let _picturing = span("picture the nodes");
            let lent = FromTheProject {
                roots: asked.roots.as_ref(),
                lies_in: match &asked.of {
                    Of::TheGraph { file } => file,
                    Of::TheSorts => "",
                },
                shared: &asked.shared,
                kept: &kept,
            };
            let images = match asked.of {
                Of::TheGraph { .. } => pictures_of_the_graph(&asked, &lent),
                Of::TheSorts => pictures_of_the_sorts(&asked.nodes, &lent),
            };

            if tells.send(Came { asked, images }).is_err() {
                return;
            }
        }
    }
}

fn without_their_places(nodes: &Nodes) -> Nodes {
    Nodes {
        each: nodes
            .each
            .iter()
            .map(|(id, node)| {
                (
                    id.clone(),
                    Node {
                        lies: None,
                        within: without_their_places(&node.within),
                        ..node.clone()
                    },
                )
            })
            .collect(),
    }
}

fn examples() -> Nodes {
    EXAMPLES
        .parse()
        .ok()
        .and_then(|table| Nodes::read(table).ok())
        .unwrap_or_default()
}

fn pictures_of_the_sorts(examples: &Nodes, lent: &FromTheProject<'_>) -> Images {
    examples
        .each
        .iter()
        .filter_map(|(name, example)| {
            let it = Id::new(THE_EXAMPLE)?;
            let node = example.within.get(&it)?;

            let image = picture_of((examples, slice::from_ref(name)), (&it, node), lent)?;

            Some((name.clone(), image))
        })
        .collect()
}

fn pictures_of_the_graph(asked: &Asked, lent: &FromTheProject<'_>) -> Images {
    let graph = (&asked.nodes, asked.within.as_slice());

    asked
        .nodes
        .at(&asked.within)
        .map(|here| {
            here.each
                .iter()
                .filter_map(|(id, node)| Some((id.clone(), picture_of(graph, (id, node), lent)?)))
                .collect()
        })
        .unwrap_or_default()
}

fn halved(image: &ColorImage) -> ColorImage {
    let [wide, high] = image.resolution();

    let half = [wide / 2, high / 2];
    let texels = image.pixels();

    let pixels = (0..half[0] * half[1])
        .map(|place| {
            let [across, down] = [2 * (place % half[0]), 2 * (place / half[0])];

            let four = [[0, 0], [1, 0], [0, 1], [1, 1]]
                .map(|[right, below]| texels[(down + below) * wide + across + right].to_array());
            let mean = |lane: usize| {
                let sum: u16 = four.iter().map(|texel| u16::from(texel[lane])).sum();

                ((sum + 2) / 4) as u8
            };

            Color32::from_rgba_premultiplied(mean(0), mean(1), mean(2), mean(3))
        })
        .collect();

    ColorImage::new(half, pixels)
}

fn nearest_in_size([whole, half]: &[TextureHandle; 2], pixels_across: f32) -> TextureId {
    if pixels_across > (ACROSS / 2) as f32 * MOST_ENLARGED {
        whole.id()
    } else {
        half.id()
    }
}

impl Pictures {
    fn thread(&mut self) -> Option<&Thread> {
        if self.thread.is_none() && !self.has_failed {
            let (asks, asked) = channel();
            let (tells, came) = channel();

            let started = Builder::new()
                .name(PICTURES_NODES.to_owned())
                .spawn(move || pictures(&asked, &tells));

            match started {
                Ok(_) => self.thread = Some(Thread { asks, came }),

                Err(error) => {
                    self.has_failed = true;
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "the nodes of a material are shown without pictures"
                    );
                }
            }
        }

        self.thread.as_ref()
    }

    fn asks(&mut self, asked: Asked) {
        if let Some(thread) = self.thread()
            && thread.asks.send(asked).is_err()
        {
            self.has_failed = true;
        }
    }

    pub fn are_awaited(&self) -> bool {
        let of_the_graph =
            self.asked_for_the_graph.is_some() && self.graph.of != self.asked_for_the_graph;
        let of_the_sorts = self.has_asked_for_the_sorts && self.sorts.of.is_none();

        !self.has_failed && (of_the_graph || of_the_sorts)
    }

    pub fn hears(&mut self, context: &Context) {
        let came: Vec<Came> = self
            .thread
            .as_ref()
            .map(|thread| thread.came.try_iter().collect())
            .unwrap_or_default();

        for Came { asked, images } in came {
            let shown = match asked.of {
                Of::TheGraph { .. } => &mut self.graph,
                Of::TheSorts => &mut self.sorts,
            };
            let mut before = std::mem::take(&mut shown.textures);

            shown.textures = images
                .into_iter()
                .map(|(id, image)| {
                    let [half, whole] = [halved(&image), image];

                    let textures = match before.remove(&id) {
                        Some([mut before, mut before_halved]) => {
                            before.set(whole, TextureOptions::LINEAR);
                            before_halved.set(half, TextureOptions::LINEAR);

                            [before, before_halved]
                        }

                        None => [whole, half].map(|image| {
                            context.load_texture(
                                format!("node {id}"),
                                image,
                                TextureOptions::LINEAR,
                            )
                        }),
                    };

                    (id, textures)
                })
                .collect();
            shown.of = Some(asked);
        }
    }

    pub fn follows(
        &mut self,
        file: &str,
        (nodes, within): (&Nodes, &[Id]),
        (roots, shared): (&Roots, &SharedValues),
    ) {
        let asked = Asked {
            of: Of::TheGraph {
                file: file.to_owned(),
            },
            nodes: without_their_places(nodes),
            within: within.to_vec(),
            roots: Some(roots.clone()),
            shared: shared.clone(),
        };

        if self.asked_for_the_graph.as_ref() != Some(&asked) {
            self.asked_for_the_graph = Some(asked.clone());
            self.asks(asked);
        }
    }

    pub fn of(
        &self,
        file: &str,
        (within, id): (&[Id], &Id),
        pixels_across: f32,
    ) -> Option<TextureId> {
        let is_of_this = self.graph.of.as_ref().is_some_and(|asked| {
            matches!(&asked.of, Of::TheGraph { file: known } if known == file)
                && asked.within == within
        });

        self.graph
            .textures
            .get(id)
            .filter(|_| is_of_this)
            .map(|sizes| nearest_in_size(sizes, pixels_across))
    }

    pub fn of_a_sort(&mut self, sort: Sort, pixels_across: f32) -> Option<TextureId> {
        if !self.has_asked_for_the_sorts {
            self.has_asked_for_the_sorts = true;

            self.asks(Asked {
                of: Of::TheSorts,
                nodes: examples(),
                within: Vec::new(),
                roots: None,
                shared: SharedValues::default(),
            });
        }

        self.sorts
            .textures
            .get(&Id::new(sort.about().name)?)
            .map(|sizes| nearest_in_size(sizes, pixels_across))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::BTreeMap};

    use laurus_runtime::SharedValues;
    use laurus_scene::nodes::{Making, Sort};

    use super::{ACROSS, FromTheProject, examples, pictures_of_the_sorts};

    #[test]
    fn every_sort_that_can_be_worked_out_by_hand_has_an_example_to_be_shown_by() {
        let kept = RefCell::new(BTreeMap::new());
        let lent = FromTheProject {
            roots: None,
            lies_in: "",
            shared: &SharedValues::default(),
            kept: &kept,
        };

        let images = pictures_of_the_sorts(&examples(), &lent);

        for about in Sort::all_of(Making::Material) {
            let is_shown_by_its_icon = matches!(
                about.sort,
                Sort::Code | Sort::Group | Sort::Takes | Sort::Gives
            );
            let image = images
                .iter()
                .find(|(id, _)| id.as_str() == about.name)
                .map(|(_, image)| image);

            assert_eq!(image.is_none(), is_shown_by_its_icon, "{}", about.name);
            assert!(
                image.is_none_or(|image| image.resolution() == [ACROSS, ACROSS]),
                "{}",
                about.name
            );
        }
    }
}
