use std::{cmp::Reverse, iter::repeat_n, mem};

use glam::{DVec3, Vec3};
use laurus_core::{
    Cluster, Grid, Group, Hierarchy, MOST_CORNERS_OF_A_CLUSTER, MOST_TRIANGLES_OF_A_CLUSTER,
    Sphere, span,
};
use meshoptimizer_rs::{
    Attributes, Limits, MeshletSettings, Positions, SimplifyOptions, SimplifySettings, VertexFlags,
    Workspace, build_meshlets_flex, partition_clusters, simplify_with_attributes,
};
use rayon::prelude::*;

use crate::{
    clusters::{strays::Tree, surface::Surface},
    tidied::ordered::{Renumbered, for_the_cache},
};

type Triangle = [u32; 3];

const FEWEST_TRIANGLES_BEFORE_A_SPLIT: usize = 42;
const SPLIT_WHERE_PIECES_LIE_APART: f32 = 2.0;
const CLUSTERS_IN_A_GROUP: usize = 8;
const MOST_LEFT_OF_A_GROUP: f64 = 0.85;
const MOST_LEFT_OF_A_ROUND: f64 = 0.97;
const A_NORMAL_WEIGHS: f32 = 1.0;
const A_SPOT_WEIGHS: f32 = 3.0;
const A_TINT_WEIGHS: f32 = 1.0;
const HALF_A_STEP: f32 = 0.5;
const STEPS_TO_THE_SMALLEST_SPHERE: u32 = 32;
const FEWEST_STEPS_ALONG_A_TRIANGLE: f32 = 3.0;
const MOST_STEPS_ALONG_A_TRIANGLE: f32 = 32.0;
const TIMES_CLOSED_IN: u32 = 6;
const TRIANGLES_CLOSED_IN_ON: usize = 16;
const ASIDE: [[f32; 2]; 6] = [
    [1.0, 0.0],
    [0.0, 1.0],
    [-1.0, 1.0],
    [-1.0, 0.0],
    [0.0, -1.0],
    [1.0, -1.0],
];
const OUTLASTS_ROUNDING: f64 = 1.0 / (1 << 18) as f64;
const OUTLASTS_ROUNDING_OF_ITS_PLACE: f64 = 1.0 / (1 << 20) as f64;

const NO_LIMITS: Limits = Limits {
    max_bytes: usize::MAX,
    max_work: u64::MAX,
};

struct Held {
    triangles: Vec<Triangle>,
    answers_for: Vec<u32>,
    made_by: Option<u32>,
}

struct Gathered {
    around: Sphere,
    error: f32,
    clusters: Vec<u32>,
    round: u32,
}

struct Lighter {
    made: Vec<Held>,
    around: Sphere,
    error: f32,
}

struct Farthest {
    off: f32,
    places: [Vec3; 3],
    at: [f32; 2],
}

struct Few {
    corners: Vec<u32>,
    places: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

struct Climb<'a> {
    surface: &'a Surface,
    grid: Grid,
    stays: &'a [bool],
    finest: Tree<'a>,
    held: Vec<Held>,
    gathered: Vec<Gathered>,
}

impl Farthest {
    fn is_told_of(&mut self, off: f32, at: [f32; 2]) {
        if off > self.off {
            self.off = off;
            self.at = at;
        }
    }
}

impl Few {
    fn of(surface: &Surface, triangles: &[Triangle]) -> Self {
        let mut corners = triangles.as_flattened().to_vec();

        corners.sort_unstable();
        corners.dedup();

        Self {
            places: corners
                .iter()
                .map(|corner| surface.places[*corner as usize].to_array())
                .collect(),
            indices: triangles
                .as_flattened()
                .iter()
                .map(|corner| corners.partition_point(|met| met < corner) as u32)
                .collect(),
            corners,
        }
    }

    fn triangles(&self, indices: &[u32]) -> Vec<Triangle> {
        indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| triangle.map(|corner| self.corners[corner as usize]))
            .collect()
    }
}

fn in_clusters(surface: &Surface, triangles: &[Triangle]) -> Option<Vec<Vec<Triangle>>> {
    let few = Few::of(surface, triangles);
    let cut = build_meshlets_flex(
        &few.indices,
        Positions::from_packed(&few.places),
        MeshletSettings {
            max_vertices: MOST_CORNERS_OF_A_CLUSTER,
            max_triangles: MOST_TRIANGLES_OF_A_CLUSTER,
        },
        FEWEST_TRIANGLES_BEFORE_A_SPLIT,
        0.0,
        SPLIT_WHERE_PIECES_LIE_APART,
        &mut Workspace::new(NO_LIMITS),
    )
    .ok()?;

    Some(
        cut.meshlets
            .iter()
            .map(|one| {
                let corners = &cut.vertices[one.vertex_offset as usize..];
                let indices: Vec<u32> = cut.triangles[one.triangle_offset as usize..]
                    [..one.triangle_count as usize * 3]
                    .iter()
                    .map(|corner| corners[usize::from(*corner)])
                    .collect();

                few.triangles(&indices)
            })
            .collect(),
    )
}

fn middle_of(all: &[(DVec3, f64)]) -> DVec3 {
    let farthest_from = |middle: DVec3| {
        all.iter()
            .map(|(at, radius)| (middle.distance(*at) + radius, *at))
            .max_by(|(one, _), (other, _)| one.total_cmp(other))
            .unwrap_or((0.0, middle))
    };
    let [least, most] = all.iter().fold(
        [DVec3::INFINITY, DVec3::NEG_INFINITY],
        |[least, most], (at, radius)| [least.min(*at - *radius), most.max(*at + *radius)],
    );

    let mut middle = (least + most) * 0.5;

    let (mut reach, mut farthest) = farthest_from(middle);
    let mut best = (reach, middle);

    for step in 0..STEPS_TO_THE_SMALLEST_SPHERE {
        middle += (farthest - middle) / f64::from(step + 2);
        (reach, farthest) = farthest_from(middle);

        if reach < best.0 {
            best = (reach, middle);
        }
    }

    best.1
}

pub fn sphere_about(all: &[(DVec3, f64)]) -> Sphere {
    let centre = middle_of(all).as_vec3();
    let reach = all
        .iter()
        .map(|(at, radius)| at.distance(centre.as_dvec3()) + radius)
        .fold(0.0, f64::max);

    let outlasts = reach * OUTLASTS_ROUNDING
        + f64::from(centre.abs().max_element()) * OUTLASTS_ROUNDING_OF_ITS_PLACE;

    Sphere {
        centre: centre.to_array(),
        radius: ((reach + outlasts) as f32).next_up(),
    }
}

impl Climb<'_> {
    fn triangles_in(&self, clusters: &[u32]) -> usize {
        clusters
            .iter()
            .map(|cluster| self.held[*cluster as usize].triangles.len())
            .sum()
    }

    fn in_groups(&self, waiting: &[u32]) -> Option<Vec<Vec<u32>>> {
        let surface = self.surface;
        let mut numbers = Renumbered::among(surface.places_met);
        let mut places = Vec::new();

        let each = || {
            waiting
                .iter()
                .map(|cluster| &self.held[*cluster as usize].triangles)
        };
        let counts: Vec<u32> = each().map(|triangles| triangles.len() as u32 * 3).collect();
        let indices: Vec<u32> = each()
            .flat_map(|triangles| triangles.as_flattened())
            .map(|corner| {
                let number = numbers.of(surface.stands_at[*corner as usize]);

                if number as usize == places.len() {
                    places.push(surface.places[*corner as usize].to_array());
                }

                number
            })
            .collect();

        let parted = partition_clusters(
            &indices,
            &counts,
            places.len(),
            Some(Positions::from_packed(&places)),
            CLUSTERS_IN_A_GROUP,
            &mut Workspace::new(NO_LIMITS),
        )
        .ok()?;
        let mut groups = vec![Vec::new(); parted.count];

        for (cluster, group) in waiting.iter().zip(&parted.assignments) {
            groups[*group as usize].push(*cluster);
        }

        Some(groups)
    }

    fn places_that_stay(&self, groups: &[Vec<u32>]) -> Vec<bool> {
        let mut stays = self.stays.to_vec();

        let mut met_by = vec![None; stays.len()];

        for (number, group) in groups.iter().enumerate() {
            for corner in group
                .iter()
                .flat_map(|cluster| self.held[*cluster as usize].triangles.as_flattened())
            {
                let place = self.surface.place_under(*corner);

                stays[place] |= *met_by[place].get_or_insert(number) != number;
            }
        }

        stays
    }

    fn halved(&self, triangles: &[Triangle], stays: &[bool]) -> Option<Vec<Triangle>> {
        let surface = self.surface;
        let few = Few::of(surface, triangles);
        let [least, most] = few.places.iter().fold(
            [Vec3::INFINITY, Vec3::NEG_INFINITY],
            |[least, most], place| [least.min((*place).into()), most.max((*place).into())],
        );

        let across = (most - least).max_element();
        let how_many = few.corners.len();

        let mut weights = vec![A_NORMAL_WEIGHS; 3];

        for set in 0..surface.sets {
            let steps: f32 = few
                .corners
                .iter()
                .map(|corner| surface.steps_a_texture_takes_at(*corner)[set])
                .sum();

            weights.extend([steps / how_many as f32 / across * A_SPOT_WEIGHS; 2]);
        }

        if !surface.tints.is_empty() {
            weights.extend([A_TINT_WEIGHS; 4]);
        }

        let first = surface.spots_of(*few.corners.first()?);
        let mut looks = Vec::with_capacity(how_many * weights.len());

        for corner in &few.corners {
            looks.extend(surface.normals[*corner as usize].to_array());

            for (spot, first) in surface.spots_of(*corner).iter().zip(first) {
                looks.extend((*spot - *first).to_array());
            }

            looks.extend(surface.tints.get(*corner as usize).into_iter().flatten());
        }

        let flags: Vec<VertexFlags> = few
            .corners
            .iter()
            .map(|corner| {
                if stays[surface.place_under(*corner)] {
                    VertexFlags::LOCK
                } else {
                    VertexFlags::EMPTY
                }
            })
            .collect();

        let looks =
            Attributes::from_interleaved(&looks, how_many, weights.len(), weights.len(), 0).ok()?;
        let lighter = simplify_with_attributes(
            &few.indices,
            Positions::from_packed(&few.places),
            looks,
            &weights,
            Some(&flags),
            SimplifySettings {
                target_index_count: triangles.len().div_ceil(2) * 3,
                target_error: f32::MAX,
                options: SimplifyOptions::REGULARIZE_LIGHT,
            },
            &mut Workspace::new(NO_LIMITS),
        )
        .ok()?;
        let is_lighter = !lighter.indices.is_empty()
            && lighter.indices.len() as f64 <= few.indices.len() as f64 * MOST_LEFT_OF_A_GROUP;

        is_lighter.then(|| few.triangles(&lighter.indices))
    }

    fn lighter(&self, group: &[u32], stays: &[bool]) -> Option<Lighter> {
        let clusters = || group.iter().map(|cluster| &self.held[*cluster as usize]);
        let whole: Vec<Triangle> = clusters()
            .flat_map(|cluster| &cluster.triangles)
            .copied()
            .collect();

        let parts = in_clusters(self.surface, &self.halved(&whole, stays)?)?;
        let lighter = parts.concat();
        let part_of: Vec<usize> = parts
            .iter()
            .enumerate()
            .flat_map(|(number, part)| repeat_n(number, part.len()))
            .collect();

        let mut made: Vec<Held> = parts
            .into_iter()
            .map(|triangles| Held {
                triangles,
                answers_for: Vec::new(),
                made_by: None,
            })
            .collect();
        let mut strays = HALF_A_STEP;

        let tree = Tree::over(self.surface, &lighter);
        let mut search = tree.search();
        let mut stands_for = 0;

        for corner in clusters().flat_map(|cluster| &cluster.answers_for) {
            let found = search.strays(*corner);

            stands_for += 1;
            strays = strays.max(found.strays);
            made[part_of[found.triangle as usize]]
                .answers_for
                .push(*corner);
        }

        let strays = strays.max(self.farthest_off(&lighter, stands_for));
        let error = self.metres(strays).max(self.error_below(group));
        let around = sphere_about(&self.spheres_in(group));
        let error = (error as f32).next_up();

        (error.is_finite() && around.radius.is_finite()).then_some(Lighter {
            made,
            around,
            error,
        })
    }

    fn farthest_off(&self, lighter: &[Triangle], stands_for: usize) -> f32 {
        let steps = (stands_for as f32 / lighter.len() as f32)
            .sqrt()
            .ceil()
            .clamp(FEWEST_STEPS_ALONG_A_TRIANGLE, MOST_STEPS_ALONG_A_TRIANGLE);

        let mut search = self.finest.search();

        let mut off = |[a, b, c]: [Vec3; 3], [right, up]: [f32; 2]| {
            search.off(a + (b - a) * right + (c - a) * up)
        };

        let mut farthest: Vec<Farthest> = lighter
            .iter()
            .map(|triangle| {
                let places = triangle.map(|corner| self.surface.places[corner as usize]);
                let mut farthest = Farthest {
                    off: 0.0,
                    places,
                    at: [0.0; 2],
                };

                for right in 0..=steps as u8 {
                    for up in 0..=steps as u8 - right {
                        let at = [right, up].map(|step| f32::from(step) / steps);

                        farthest.is_told_of(off(places, at), at);
                    }
                }

                farthest
            })
            .collect();

        farthest.sort_by(|one, other| other.off.total_cmp(&one.off));
        farthest.truncate(TRIANGLES_CLOSED_IN_ON);

        for farthest in &mut farthest {
            let mut apart = 0.5 / steps;

            for _ in 0..TIMES_CLOSED_IN {
                let about = farthest.at;

                for aside in ASIDE {
                    let at = [about[0] + aside[0] * apart, about[1] + aside[1] * apart];

                    if at[0].min(at[1]) >= 0.0 && at[0] + at[1] <= 1.0 {
                        farthest.is_told_of(off(farthest.places, at), at);
                    }
                }

                apart *= 0.5;
            }
        }

        farthest
            .iter()
            .map(|farthest| farthest.off)
            .fold(0.0, f32::max)
    }

    fn metres(&self, steps: f32) -> f64 {
        f64::from(steps) * f64::from(self.grid.half) / f64::from(i16::MAX)
    }

    fn made(&self, group: &[u32]) -> impl Iterator<Item = &Gathered> {
        group
            .iter()
            .filter_map(|cluster| self.held[*cluster as usize].made_by)
            .map(|by| &self.gathered[by as usize])
    }

    fn error_below(&self, group: &[u32]) -> f64 {
        self.made(group)
            .map(|below| f64::from(below.error) * (1.0 + OUTLASTS_ROUNDING))
            .fold(0.0, f64::max)
    }

    fn spheres_in(&self, group: &[u32]) -> Vec<(DVec3, f64)> {
        let middle = Vec3::from(self.grid.centre).as_dvec3();
        let of_the_finest = group
            .iter()
            .map(|cluster| &self.held[*cluster as usize])
            .filter(|cluster| cluster.made_by.is_none())
            .flat_map(|cluster| cluster.triangles.as_flattened())
            .map(|corner| {
                let place = self.surface.places[*corner as usize]
                    .to_array()
                    .map(|steps| self.metres(steps));

                (middle + DVec3::from(place), 0.0)
            });
        let of_what_was_made = self.made(group).map(|below| {
            let Sphere { centre, radius } = below.around;

            (Vec3::from(centre).as_dvec3(), f64::from(radius))
        });

        of_the_finest.chain(of_what_was_made).collect()
    }

    fn rounds(&mut self) {
        let mut waiting: Vec<u32> = (0..self.held.len() as u32).collect();

        for round in 0.. {
            if waiting.len() < 2 {
                return;
            }

            let Some(groups) = self.in_groups(&waiting) else {
                return;
            };
            let stays = self.places_that_stay(&groups);

            let lighter: Vec<Option<Lighter>> = groups
                .par_iter()
                .map_init(
                    || span("lighten clusters"),
                    |_, group| self.lighter(group, &stays),
                )
                .collect();

            let before = self.triangles_in(&waiting);

            waiting.clear();

            for (clusters, lighter) in groups.into_iter().zip(lighter) {
                let Some(Lighter {
                    made,
                    around,
                    error,
                }) = lighter
                else {
                    waiting.extend(clusters);

                    continue;
                };
                let first = self.held.len() as u32;
                let made_by = Some(self.gathered.len() as u32);

                self.held
                    .extend(made.into_iter().map(|made| Held { made_by, ..made }));
                waiting.extend(first..self.held.len() as u32);
                self.gathered.push(Gathered {
                    around,
                    error,
                    clusters,
                    round,
                });
            }

            if self.triangles_in(&waiting) as f64 > before as f64 * MOST_LEFT_OF_A_ROUND {
                return;
            }
        }
    }

    fn laid_out(&self) -> Hierarchy {
        let mut goes_on = vec![false; self.held.len()];

        for cluster in self.gathered.iter().flat_map(|group| &group.clusters) {
            goes_on[*cluster as usize] = true;
        }

        let topmost = (0..self.held.len() as u32).filter(|cluster| !goes_on[*cluster as usize]);
        let mut from_the_top: Vec<usize> = (0..self.gathered.len()).collect();

        from_the_top.sort_by_key(|group| Reverse(self.gathered[*group].round));

        let mut becomes = vec![0; self.gathered.len()];

        for (group, number) in from_the_top.iter().zip(0..) {
            becomes[*group] = number;
        }

        let mut numbers = Renumbered::among(self.surface.places.len());
        let mut hierarchy = Hierarchy::default();

        for cluster in topmost {
            self.lays(&mut hierarchy, &mut numbers, &becomes, cluster);
            hierarchy.topmost += 1;
        }

        for group in from_the_top {
            let Gathered {
                around,
                error,
                ref clusters,
                ..
            } = self.gathered[group];

            for cluster in clusters {
                self.lays(&mut hierarchy, &mut numbers, &becomes, *cluster);
            }

            hierarchy.groups.push(Group {
                around,
                error,
                clusters: clusters.len() as u32,
            });
        }

        hierarchy
    }

    fn lays(
        &self,
        hierarchy: &mut Hierarchy,
        numbers: &mut Renumbered,
        becomes: &[u32],
        cluster: u32,
    ) {
        let Held {
            triangles, made_by, ..
        } = &self.held[cluster as usize];

        numbers.forgets();

        let own: Vec<Triangle> = triangles
            .iter()
            .map(|triangle| triangle.map(|corner| numbers.of(corner)))
            .collect();
        let met = numbers.met().to_vec();

        numbers.forgets();
        hierarchy.triangles.extend(
            for_the_cache(&own, met.len())
                .iter()
                .map(|triangle| triangle.map(|corner| numbers.of(met[corner as usize]) as u8)),
        );
        hierarchy.corners.extend(
            numbers
                .met()
                .iter()
                .map(|corner| self.surface.first_alike[*corner as usize]),
        );
        hierarchy.clusters.push(Cluster {
            made_by: made_by.map(|by| becomes[by as usize]),
            corners: met.len() as u8,
            triangles: triangles.len() as u8,
        });
    }
}

pub fn climbed(surface: &Surface, grid: Grid, stays: &[bool]) -> Hierarchy {
    if surface.triangles.is_empty() {
        return Hierarchy::default();
    }

    let Some(finest) = in_clusters(surface, &surface.triangles) else {
        return Hierarchy::default();
    };
    let mut is_answered_for = vec![false; surface.places.len()];

    let held = finest
        .into_iter()
        .map(|triangles| Held {
            answers_for: triangles
                .as_flattened()
                .iter()
                .copied()
                .filter(|corner| !mem::replace(&mut is_answered_for[*corner as usize], true))
                .collect(),
            triangles,
            made_by: None,
        })
        .collect();

    let mut climb = Climb {
        surface,
        grid,
        stays,
        finest: Tree::over(surface, &surface.triangles),
        held,
        gathered: Vec::new(),
    };

    climb.rounds();

    climb.laid_out()
}
