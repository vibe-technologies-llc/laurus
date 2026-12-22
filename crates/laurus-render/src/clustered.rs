use glam::Vec3;
use laurus_core::{BYTES_OF_A_CORNER, Grid, Group, Hierarchy, Stage};
use laurus_vk::Placed;

use crate::{bodies::reach_over, culling::SLOTS_OF_A_GROUP};

const CLUSTERS_OF_A_PAGE: usize = SLOTS_OF_A_GROUP as usize;
const NONE: u32 = u32::MAX;
const NEVER_SERVED: f32 = f32::MAX;
const ALWAYS_SERVED: f32 = -1.0;
const LEVELS_FROM: u32 = 8;
const MOST_LEVELS: u32 = 0xff;
const WORDS_OF_A_HEADING: usize = 12;
const WORDS_OF_A_GROUP: usize = 5;
const WORDS_OF_A_PAGE: usize = 2;
const WORDS_OF_A_CLUSTER: usize = 7;
const INDICES_OF_A_TRIANGLE: usize = 3;
const BYTES_OF_A_WORD: usize = 4;

#[derive(Clone)]
pub struct Clustered {
    pub placed: Placed,
    pub indices: u32,
    pub pages: u32,
    pub clusters: u32,
}

pub struct Written {
    pub words: Vec<u8>,
    pub indices: Vec<u32>,
    pub pages: u32,
    pub clusters: u32,
}

const fn bytes_of_so_many(groups: usize, clusters: usize, triangles: usize) -> u64 {
    let words = WORDS_OF_A_HEADING
        + groups * WORDS_OF_A_GROUP
        + clusters.div_ceil(CLUSTERS_OF_A_PAGE) * WORDS_OF_A_PAGE
        + clusters * WORDS_OF_A_CLUSTER
        + triangles * INDICES_OF_A_TRIANGLE;

    (words * BYTES_OF_A_WORD) as u64
}

pub fn bytes_of_clusters(stage: &Stage) -> u64 {
    bytes_of_so_many(
        stage.groups as usize,
        stage.clusters as usize,
        stage.triangles as usize,
    )
}

pub fn bytes_of_a_hierarchy(hierarchy: &Hierarchy) -> u64 {
    if hierarchy.is_empty() {
        return 0;
    }

    let clusters = hierarchy.clusters.len();
    let triangles: usize = hierarchy
        .clusters
        .iter()
        .map(|cluster| usize::from(cluster.triangles))
        .sum();

    bytes_of_so_many(hierarchy.groups.len(), clusters, triangles)
}

fn least_and_most(corners: &[u8], own: &[u32]) -> [[i16; 3]; 2] {
    let corners = corners.as_chunks::<BYTES_OF_A_CORNER>().0;
    let mut span = [[i16::MAX; 3], [i16::MIN; 3]];

    for corner in own.iter().map(|corner| corners[*corner as usize]) {
        for axis in 0..3 {
            let step = i16::from_le_bytes([corner[axis * 2], corner[axis * 2 + 1]]);

            span[0][axis] = span[0][axis].min(step);
            span[1][axis] = span[1][axis].max(step);
        }
    }

    span
}

fn levels_of(hierarchy: &Hierarchy) -> Vec<u32> {
    let goes_into: Vec<Option<u32>> = hierarchy.each_goes_into().collect();
    let mut above = vec![0; hierarchy.groups.len()];
    let mut levels = vec![0; hierarchy.clusters.len()];

    for (number, cluster) in hierarchy.clusters.iter().enumerate().rev() {
        let level = cluster.made_by.map_or(0, |group| above[group as usize]);

        levels[number] = level;

        if let Some(group) = goes_into[number] {
            let above = &mut above[group as usize];

            *above = (level + 1).max(*above);
        }
    }

    levels
}

fn sphere_about(groups: &[Group], centre: Vec3) -> f32 {
    groups
        .iter()
        .map(|group| centre.distance(group.around.centre.into()) + group.around.radius)
        .fold(0.0, f32::max)
}

pub fn written(hierarchy: &Hierarchy, grid: &Grid, corners: &[u8], finest: u32) -> Written {
    let order = hierarchy.finest_first();
    let goes_into: Vec<Option<u32>> = hierarchy.each_goes_into().collect();
    let levels = levels_of(hierarchy);
    let over = reach_over(corners);
    let pages = order.len().div_ceil(CLUSTERS_OF_A_PAGE);

    let mut firsts = Vec::with_capacity(order.len());
    let mut indices = Vec::new();
    let mut boxes = Vec::with_capacity(order.len());
    let each: Vec<_> = hierarchy.each().collect();

    for number in &order {
        let cluster = &each[*number as usize];

        firsts.push(finest + (indices.len() / 3) as u32);
        boxes.push(least_and_most(corners, cluster.corners));
        indices.extend(cluster.indices().flatten());
    }

    let error_of = |group: Option<u32>, otherwise: f32| {
        group.map_or(otherwise, |group| {
            hierarchy.groups[group as usize].error / grid.half
        })
    };
    let page_errors = |of: &dyn Fn(usize) -> f32, worse: fn(f32, f32) -> f32| -> Vec<f32> {
        order
            .chunks(CLUSTERS_OF_A_PAGE)
            .map(|page| {
                page.iter()
                    .map(|number| of(*number as usize))
                    .reduce(worse)
                    .unwrap_or_default()
            })
            .collect()
    };

    let largest_above = page_errors(
        &|number| error_of(goes_into[number], NEVER_SERVED),
        f32::max,
    );
    let least_below = page_errors(
        &|number| error_of(hierarchy.clusters[number].made_by, ALWAYS_SERVED),
        f32::min,
    );

    let of_the_finest = hierarchy
        .clusters
        .iter()
        .filter(|cluster| cluster.made_by.is_none())
        .map(|cluster| u32::from(cluster.triangles))
        .sum::<u32>();
    let middle = Vec3::from(grid.centre) + over.centre * grid.half;
    let radius = sphere_about(&hierarchy.groups, middle) / grid.half;

    let mut words = Vec::new();

    let mut writes = |bytes: [u8; 4]| words.extend(bytes);

    for count in [
        pages as u32,
        order.len() as u32,
        hierarchy.groups.len() as u32,
        finest + of_the_finest,
        finest * 3,
    ] {
        writes(count.to_ne_bytes());
    }

    for part in [over.centre, over.half]
        .into_iter()
        .flat_map(|part| part.to_array())
        .chain([radius])
    {
        writes(part.to_ne_bytes());
    }

    for group in &hierarchy.groups {
        let centre = (Vec3::from(group.around.centre) - Vec3::from(grid.centre)) / grid.half;

        for part in centre.to_array() {
            writes(part.to_ne_bytes());
        }

        writes((group.around.radius / grid.half).to_ne_bytes());
        writes((group.error / grid.half).to_ne_bytes());
    }

    for (above, below) in largest_above.iter().zip(&least_below) {
        writes(above.to_ne_bytes());
        writes(below.to_ne_bytes());
    }

    for ((number, first), [least, most]) in order.iter().zip(&firsts).zip(&boxes) {
        let number = *number as usize;
        let cluster = &hierarchy.clusters[number];
        let level = levels[number].min(MOST_LEVELS);

        writes(goes_into[number].unwrap_or(NONE).to_ne_bytes());
        writes(cluster.made_by.unwrap_or(NONE).to_ne_bytes());
        writes(first.to_ne_bytes());
        writes((u32::from(cluster.triangles) | level << LEVELS_FROM).to_ne_bytes());

        for pair in [
            [least[0], least[1]],
            [least[2], most[0]],
            [most[1], most[2]],
        ] {
            let [low, high] = pair.map(i16::to_le_bytes);

            writes([low[0], low[1], high[0], high[1]]);
        }
    }

    Written {
        words,
        indices,
        pages: pages as u32,
        clusters: order.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use laurus_core::{Cluster, Corner, Grid, Group, Hierarchy, Sphere};

    use super::{
        ALWAYS_SERVED, NEVER_SERVED, NONE, WORDS_OF_A_CLUSTER, WORDS_OF_A_GROUP,
        WORDS_OF_A_HEADING, WORDS_OF_A_PAGE, bytes_of_a_hierarchy, written,
    };

    const FINEST: u32 = 3;

    fn strip() -> (Grid, Vec<u8>) {
        let places: [[f32; 3]; 5] =
            [0.0, 1.0, 2.0, 3.0, 4.0].map(|along| [along, (along as u32 % 2) as f32, 0.0]);
        let grid = Grid::around(places).expect("a grid");

        let corners = places
            .iter()
            .flat_map(|position| {
                grid.packed(&Corner {
                    position: *position,
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                })
            })
            .collect();

        (grid, corners)
    }

    fn one_made_of_two() -> Hierarchy {
        let of = |made_by, corners, triangles| Cluster {
            made_by,
            corners,
            triangles,
        };

        Hierarchy {
            topmost: 1,
            groups: vec![Group {
                around: Sphere {
                    centre: [2.0, 0.5, 0.0],
                    radius: 2.5,
                },
                error: 0.25,
                clusters: 2,
            }],
            clusters: vec![of(Some(0), 3, 1), of(None, 3, 1), of(None, 4, 2)],
            corners: vec![0, 1, 4, 0, 1, 2, 1, 2, 3, 4],
            triangles: vec![[0, 1, 2], [0, 1, 2], [0, 1, 2], [2, 1, 3]],
        }
    }

    #[test]
    fn clusters_are_written_the_finest_first_after_the_triangles_of_the_mesh() {
        let (grid, corners) = strip();

        let found = written(&one_made_of_two(), &grid, &corners, FINEST);
        let words: Vec<u32> = found
            .words
            .as_chunks()
            .0
            .iter()
            .map(|word| u32::from_ne_bytes(*word))
            .collect();

        assert_eq!((found.pages, found.clusters), (1, 3));
        assert_eq!(found.indices, [1, 2, 3, 3, 2, 4, 0, 1, 2, 0, 1, 4]);
        assert_eq!(words[..5], [1, 3, 1, FINEST + 3, FINEST * 3]);

        let page = WORDS_OF_A_HEADING + WORDS_OF_A_GROUP;
        let clusters: Vec<&[u32]> = words[page + WORDS_OF_A_PAGE..]
            .chunks(WORDS_OF_A_CLUSTER)
            .map(|cluster| &cluster[..4])
            .collect();

        assert_eq!(
            words[page..page + WORDS_OF_A_PAGE],
            [NEVER_SERVED, ALWAYS_SERVED].map(f32::to_bits)
        );
        assert_eq!(
            clusters,
            [
                [0, NONE, FINEST, 2],
                [0, NONE, FINEST + 2, 1],
                [NONE, 0, FINEST + 3, 1 | 1 << 8],
            ]
        );
    }

    #[test]
    fn a_hierarchy_takes_as_many_bytes_as_it_is_said_to() {
        let (grid, corners) = strip();
        let hierarchy = one_made_of_two();

        let found = written(&hierarchy, &grid, &corners, FINEST);

        assert_eq!(
            bytes_of_a_hierarchy(&hierarchy),
            (found.words.len() + size_of_val(&found.indices[..])) as u64
        );
        assert_eq!(bytes_of_a_hierarchy(&Hierarchy::default()), 0);
    }
}
