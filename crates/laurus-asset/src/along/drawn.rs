use std::{ops::Range, slice};

use glam::{DVec3, Vec2, Vec3};
use laurus_core::{BYTES_OF_A_CORNER, Besides, Corner, Grid};

use crate::{
    along::{
        runs::{Joined, runs_of, whole_units},
        track::{Station, Track},
    },
    model::{BYTES_OF_A_NAME, Follows, Material, Model, Placing},
    tidied,
};

const FEWEST_TIMES_A_PICTURE_IS_LAID: u32 = 8;
const SHARPEST_THAT_IS_SMOOTH: f32 = 40.0;
const SHARE_THAT_MAKES_A_SIDE: f32 = 0.3;
const SHORTEST_PART: f64 = 8.0;
const LONGEST_PART: f64 = 32.0;
const REACHES_A_PART: f64 = 64.0;
const MOST_STATIONS_OF_A_PART: usize = 64;
const DRAWN_AS: u32 = 1;
const THE_ONLY_MATERIAL: u32 = 0;
static THE_ONLY_ONE: [Material; 1] = [Material::PLAIN];
const IN_PLACE: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rim {
    at: Vec2,
    faces: Vec2,
    across: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Face {
    rims: Vec<Rim>,
    middle: Vec2,
    runs_back: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Lid {
    corners: Vec<Vec2>,
    triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Outline<'a> {
    pub corners: &'a [Vec2],
    pub triangles: &'a [[u32; 3]],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    faces: Vec<Face>,
    lids: Vec<Lid>,
    covers: f32,
    is_closed: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Run {
    stations: Range<usize>,
    along: Vec<Vec<f64>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: [u8; BYTES_OF_A_NAME],
    pub middle: DVec3,
    pub reach: DVec3,
    pub is_moulded: bool,
    number: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Piece {
    middle: DVec3,
    stations: Range<usize>,
    run: usize,
    lidded: [bool; 2],
}

pub trait Draws: Send + Sync {
    fn parts(&self) -> &[Part];

    fn across(&self) -> f64;

    fn strips(&self, part: &Part) -> Vec<Strip>;

    fn materials(&self, _part: &Part) -> &[Material] {
        &THE_ONLY_ONE
    }

    fn cooked(&self, part: &Part) -> Option<Model> {
        modelled(&self.strips(part), self.materials(part))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    track: Track,
    skin: Skin,
    runs: Vec<Run>,
    half: f32,
    pieces: Vec<Piece>,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub grid: Grid,
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub material: u32,
    pub besides: Besides<Vec<u8>>,
}

fn way_around(corners: &[Vec2], from: usize) -> Vec2 {
    (corners[(from + 1) % corners.len()] - corners[from]).normalize_or_zero()
}

fn outward(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}

fn faces_around(corners: &[Vec2], covers: f32) -> Vec<Face> {
    let count = corners.len();

    let is_sharp = |corner: usize| {
        let [before, after] =
            [(corner + count - 1) % count, corner].map(|from| way_around(corners, from));

        before.dot(after) < SHARPEST_THAT_IS_SMOOTH.to_radians().cos()
    };
    let lowest = (0..count)
        .min_by(|one, other| corners[*one].y.total_cmp(&corners[*other].y))
        .unwrap_or(0);

    let sharp: Vec<usize> = (0..count).filter(|corner| is_sharp(*corner)).collect();
    let starts = if sharp.is_empty() {
        vec![lowest]
    } else {
        sharp
    };
    let is_all_smooth = starts.len() == 1 && !is_sharp(starts[0]);

    let faces_at = |corner: usize| {
        let [before, after] =
            [(corner + count - 1) % count, corner].map(|from| way_around(corners, from));

        (outward(before) + outward(after)).normalize_or(outward(after))
    };

    (0..starts.len())
        .map(|start| {
            let from = starts[start];
            let to = starts[(start + 1) % starts.len()];

            let sides = match (to + count - from) % count {
                0 => count,
                sides => sides,
            };

            let around: Vec<usize> = (0..=sides).map(|side| (from + side) % count).collect();
            let length: f32 = around
                .windows(2)
                .map(|pair| corners[pair[0]].distance(corners[pair[1]]))
                .sum();
            let climbs = corners[to].y - corners[from].y;

            let runs_back = climbs < -SHARE_THAT_MAKES_A_SIDE * length;

            let mut gone = 0.0;
            let mut weighed = Vec2::ZERO;
            let mut rims = Vec::with_capacity(sides + 1);

            for (nth, corner) in around.iter().enumerate() {
                let at = corners[*corner];

                if let Some(before) = nth.checked_sub(1).map(|before| corners[around[before]]) {
                    let metres = before.distance(at);

                    gone += metres;
                    weighed += before.midpoint(at) * metres;
                }

                let faces = match nth {
                    0 if !is_all_smooth => outward(way_around(corners, from)),

                    last if last == sides && !is_all_smooth => {
                        outward(way_around(corners, around[sides - 1]))
                    }

                    _ => faces_at(*corner),
                };

                rims.push(Rim {
                    at,
                    faces,
                    across: if runs_back { gone - length } else { -gone } / covers,
                });
            }

            Face {
                rims,
                middle: weighed / length.max(f32::MIN_POSITIVE),
                runs_back,
            }
        })
        .collect()
}

impl Skin {
    pub fn of(outlines: &[Outline<'_>], aside: f32, covers: f32, is_closed: bool) -> Self {
        let shifted = |outline: &Outline<'_>| -> Vec<Vec2> {
            outline
                .corners
                .iter()
                .map(|corner| *corner + Vec2::X * aside)
                .collect()
        };
        let drawable = || outlines.iter().filter(|outline| outline.corners.len() > 2);

        Self {
            faces: drawable()
                .flat_map(|outline| faces_around(&shifted(outline), covers))
                .collect(),
            lids: drawable()
                .map(|outline| Lid {
                    corners: shifted(outline),
                    triangles: outline.triangles.to_vec(),
                })
                .collect(),
            covers,
            is_closed,
        }
    }

    fn reach(&self) -> f32 {
        self.faces
            .iter()
            .flat_map(|face| &face.rims)
            .map(|rim| rim.at.length())
            .fold(0.0, f32::max)
    }

    fn across(&self) -> f64 {
        let [least, most] = self.faces.iter().flat_map(|face| &face.rims).fold(
            [Vec2::INFINITY, Vec2::NEG_INFINITY],
            |[least, most], rim| [least.min(rim.at), most.max(rim.at)],
        );

        f64::from((most - least).max(Vec2::ZERO).length())
    }

    fn hashed_into(&self, hasher: &mut blake3::Hasher) {
        for face in &self.faces {
            hasher.update(&(face.rims.len() as u32).to_le_bytes());
            hasher.update(&[u8::from(face.runs_back)]);

            for Rim { at, faces, across } in &face.rims {
                for part in [at.x, at.y, faces.x, faces.y, *across] {
                    hasher.update(&part.to_le_bytes());
                }
            }
        }
    }
}

pub(super) fn beside(station: &Station, corner: Vec2) -> DVec3 {
    let corner = corner.as_dvec2();
    let away = station.side * corner.x + station.up * corner.y;

    station.at + station.bends.map_or(away, |bend| bend.keeps(away))
}

fn faces(station: &Station, out: Vec2) -> Vec3 {
    let around = station.side * f64::from(-out.y) + station.up * f64::from(out.x);
    let plainly = station.side * f64::from(out.x) + station.up * f64::from(out.y);

    station
        .leads
        .cross(around)
        .normalize_or(plainly.normalize_or(DVec3::Y))
        .as_vec3()
}

pub(crate) fn tangent(along: Vec3, normal: Vec3) -> [f32; 4] {
    along
        .reject_from(normal)
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector())
        .extend(1.0)
        .to_array()
}

impl Run {
    fn of(track: &Track, skin: &Skin, stations: Range<usize>, ends_as_it_comes: bool) -> Self {
        let along = skin
            .faces
            .iter()
            .map(|face| {
                let middles: Vec<DVec3> = track.stations[stations.start..=stations.end]
                    .iter()
                    .map(|station| beside(station, face.middle))
                    .collect();

                let mut gone = vec![0.0];

                for pair in middles.windows(2) {
                    gone.push(gone[gone.len() - 1] + pair[0].distance(pair[1]));
                }

                let metres = gone[gone.len() - 1];
                let covers = f64::from(skin.covers);

                let times = if ends_as_it_comes {
                    metres / covers
                } else {
                    whole_units(metres, covers)
                };
                let each = times / metres.max(f64::MIN_POSITIVE);

                gone.iter().map(|gone| gone * each).collect()
            })
            .collect();

        Self { stations, along }
    }
}

fn parts_of(track: &Track, stretch: Range<usize>, longest: f64) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut from = stretch.start;
    let mut metres = 0.0;

    for station in stretch.start..stretch.end {
        let goes = track.stations[station]
            .at
            .distance(track.stations[station + 1].at);

        if station > from && (metres + goes > longest || station - from == MOST_STATIONS_OF_A_PART)
        {
            parts.push(from..station);
            from = station;
            metres = 0.0;
        }

        metres += goes;
    }

    parts.push(from..stretch.end);

    parts
}

impl Drawn {
    pub fn of(track: Track, skin: Skin) -> Self {
        let reach = f64::from(skin.reach());
        let longest_step = track
            .stations
            .windows(2)
            .map(|pair| pair[0].at.distance(pair[1].at))
            .fold(0.0, f64::max);

        let longest = (reach * REACHES_A_PART).clamp(SHORTEST_PART, LONGEST_PART);
        let half = (longest.max(longest_step) / 2.0 + reach * 2.0)
            .log2()
            .ceil()
            .exp2() as f32;

        let lengths = track.metres_of_each_stretch();
        let stretches: Vec<Range<usize>> = track.stretches().collect();
        let of_stretches = runs_of(
            &lengths,
            f64::from(skin.covers),
            Joined::UntilThereAre(FEWEST_TIMES_A_PICTURE_IS_LAID),
        );
        let count = of_stretches.len();

        let runs: Vec<Run> = of_stretches
            .iter()
            .enumerate()
            .map(|(number, run)| {
                let stations = stretches[run.start].start..stretches[run.end - 1].end;

                Run::of(
                    &track,
                    &skin,
                    stations,
                    number + 1 == count && !track.closes,
                )
            })
            .collect();

        let mut drawn = Self {
            track,
            skin,
            runs,
            half,
            pieces: Vec::new(),
            parts: Vec::new(),
        };

        if drawn.skin.faces.is_empty() {
            return drawn;
        }

        let pieces: Vec<(usize, Range<usize>)> = of_stretches
            .iter()
            .enumerate()
            .flat_map(|(run, of)| {
                stretches[of.clone()]
                    .iter()
                    .map(move |stretch| (run, stretch))
            })
            .flat_map(|(run, stretch)| {
                parts_of(&drawn.track, stretch.clone(), longest)
                    .into_iter()
                    .map(move |stations| (run, stations))
            })
            .collect();

        for (run, stations) in pieces {
            drawn.takes(run, stations);
        }

        drawn
    }

    pub fn across(&self) -> f64 {
        self.skin.across()
    }

    pub const fn track(&self) -> &Track {
        &self.track
    }

    fn step(&self) -> f64 {
        f64::from(self.half) / f64::from(i16::MAX)
    }

    fn takes(&mut self, run: usize, stations: Range<usize>) {
        let ends = !self.track.closes && self.skin.is_closed;
        let lidded = [
            ends && stations.start == 0,
            ends && stations.end + 1 == self.track.stations.len(),
        ];

        let within = &self.track.stations[stations.start..=stations.end];
        let least = within
            .iter()
            .fold(DVec3::INFINITY, |least, station| least.min(station.at));
        let most = within
            .iter()
            .fold(DVec3::NEG_INFINITY, |most, station| most.max(station.at));

        let step = self.step();
        let middle = (least.midpoint(most) / step).round() * step;
        let reach = (most - least) / 2.0 + f64::from(self.skin.reach()) + step;

        let piece = Piece {
            middle,
            stations,
            run,
            lidded,
        };

        self.parts.push(Part {
            name: self.name_of(&piece),
            middle,
            reach,
            is_moulded: false,
            number: self.pieces.len(),
        });
        self.pieces.push(piece);
    }

    fn name_of(&self, piece: &Piece) -> [u8; BYTES_OF_A_NAME] {
        let mut hasher = blake3::Hasher::new();

        hasher.update(b"drawn along a curve");
        hasher.update(&DRAWN_AS.to_le_bytes());
        hasher.update(&self.half.to_le_bytes());
        hasher.update(&self.skin.covers.to_le_bytes());
        hasher.update(&piece.lidded.map(u8::from));
        self.skin.hashed_into(&mut hasher);

        let reach = f64::from(self.skin.reach());

        for number in piece.stations.clone().chain([piece.stations.end]) {
            let station = &self.track.stations[number];
            let bends = station
                .bends
                .filter(|bend| bend.room.min(bend.room_behind) < reach);
            let (inward, rooms) = bends.map_or((DVec3::ZERO, [reach; 2]), |bend| {
                (
                    bend.inward,
                    [bend.room, bend.room_behind].map(|room| room.min(reach)),
                )
            });

            for way in [
                station.at - piece.middle,
                station.leads,
                station.up,
                station.side,
                inward,
            ] {
                for part in way.to_array() {
                    hasher.update(&part.to_le_bytes());
                }
            }

            for room in rooms {
                hasher.update(&room.to_le_bytes());
            }
        }

        for along in self.along_of(piece) {
            for gone in along {
                hasher.update(&gone.to_le_bytes());
            }
        }

        *hasher.finalize().as_bytes()
    }

    fn along_of(&self, piece: &Piece) -> Vec<Vec<f32>> {
        let run = &self.runs[piece.run];
        let first = piece.stations.start - run.stations.start;
        let last = piece.stations.end - run.stations.start;

        run.along
            .iter()
            .map(|along| {
                let whole = along[first].floor();

                along[first..=last]
                    .iter()
                    .map(|gone| (gone - whole) as f32)
                    .collect()
            })
            .collect()
    }

    pub fn strip(&self, part: &Part) -> Strip {
        let piece = &self.pieces[part.number];
        let step = self.step();
        let grid = Grid {
            centre: [0.0; 3],
            half: self.half,
        };
        let stations = &self.track.stations[piece.stations.start..=piece.stations.end];

        let mut strip = Strip {
            grid,
            corners: Vec::new(),
            indices: Vec::new(),
            material: THE_ONLY_MATERIAL,
            besides: Besides::default(),
        };
        let in_steps = |at: DVec3| {
            let origin = (part.middle / step).round();

            (((at / step).round() - origin) * step).as_vec3().to_array()
        };

        for (face, along) in self.skin.faces.iter().zip(self.along_of(piece)) {
            let first = strip.corners.len() as u32;
            let row = face.rims.len() as u32;
            let handed = if face.runs_back { -1.0 } else { 1.0 };

            for (station, along) in stations.iter().zip(along) {
                strip.corners.extend(face.rims.iter().map(|rim| {
                    let normal = faces(station, rim.faces);

                    Corner {
                        position: in_steps(beside(station, rim.at)),
                        normal: normal.to_array(),
                        tangent: tangent(station.leads.as_vec3() * handed, normal),
                        at: [along * handed, rim.across],
                    }
                }));
            }

            for station in 0..stations.len() as u32 - 1 {
                for rim in 0..row - 1 {
                    let near = first + station * row + rim;
                    let far = near + row;

                    strip.takes([near, far, near + 1]);
                    strip.takes([near + 1, far, far + 1]);
                }
            }
        }

        let ends = [(&stations[0], 1.0), (&stations[stations.len() - 1], -1.0)];

        for ((station, seen_from), _) in ends
            .into_iter()
            .zip(piece.lidded)
            .filter(|(_, is_lidded)| *is_lidded)
        {
            let normal = (station.side.cross(station.up) * seen_from).as_vec3();

            for lid in &self.skin.lids {
                let first = strip.corners.len() as u32;

                strip
                    .corners
                    .extend(lid.corners.iter().map(|corner| Corner {
                        position: in_steps(beside(station, *corner)),
                        normal: normal.to_array(),
                        tangent: tangent(station.side.as_vec3() * seen_from as f32, normal),
                        at: [
                            corner.x * seen_from as f32 / self.skin.covers,
                            -corner.y / self.skin.covers,
                        ],
                    }));

                for triangle in &lid.triangles {
                    let [a, b, c] = triangle.map(|corner| first + corner);

                    strip.takes(if seen_from > 0.0 {
                        [a, b, c]
                    } else {
                        [a, c, b]
                    });
                }
            }
        }

        strip
    }
}

impl Draws for Drawn {
    fn parts(&self) -> &[Part] {
        &self.parts
    }

    fn across(&self) -> f64 {
        Self::across(self)
    }

    fn strips(&self, part: &Part) -> Vec<Strip> {
        vec![Self::strip(self, part)]
    }
}

impl Part {
    pub(crate) const fn alone(name: [u8; BYTES_OF_A_NAME], middle: DVec3, reach: DVec3) -> Self {
        Self {
            name,
            middle,
            reach,
            is_moulded: false,
            number: 0,
        }
    }

    pub(super) const fn moulded(
        name: [u8; BYTES_OF_A_NAME],
        middle: DVec3,
        reach: DVec3,
        number: usize,
    ) -> Self {
        Self {
            name,
            middle,
            reach,
            is_moulded: true,
            number,
        }
    }

    pub(super) const fn number(&self) -> usize {
        self.number
    }
}

impl Strip {
    pub(crate) fn takes(&mut self, triangle: [u32; 3]) {
        let [a, b, c] = triangle.map(|corner| self.corners[corner as usize].position);

        if a != b && b != c && c != a {
            self.indices.extend(triangle);
        }
    }

    pub fn packed(&self) -> Vec<[u8; BYTES_OF_A_CORNER]> {
        self.corners
            .iter()
            .map(|corner| self.grid.packed(corner))
            .collect()
    }

    pub fn cooked(&self) -> Option<Model> {
        modelled(slice::from_ref(self), &THE_ONLY_ONE)
    }
}

fn modelled(strips: &[Strip], materials: &[Material]) -> Option<Model> {
    let meshes: Vec<_> = strips
        .iter()
        .filter_map(|strip| {
            tidied::laid_out(
                strip.grid,
                strip.packed(),
                strip.besides.clone(),
                &strip.indices,
                strip.material,
            )
        })
        .collect();

    if meshes.is_empty() {
        return None;
    }

    let placings = (0..meshes.len() as u32)
        .map(|mesh| Placing {
            mesh,
            rows: IN_PLACE,
            follows: Follows::Nothing,
            morphs: None,
        })
        .collect();
    let model = Model {
        materials: materials.to_vec(),
        meshes,
        placings,
        ..Model::default()
    };

    Some(model.in_hierarchies_that_keep_their_borders())
}
