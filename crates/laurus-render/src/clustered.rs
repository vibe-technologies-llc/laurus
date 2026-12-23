use glam::Vec3;
use laurus_core::{
    BYTES_OF_A_CORNER, Grid, Group, Hierarchy, MOST_CORNERS_OF_A_CLUSTER,
    MOST_TRIANGLES_OF_A_CLUSTER, OneCluster, Stage,
};
use laurus_vk::Placed;

use crate::{bodies::reach_over, culling::SLOTS_OF_A_GROUP};

const CLUSTERS_OF_A_PAGE: usize = SLOTS_OF_A_GROUP as usize;
const NONE: u32 = u32::MAX;
const NEVER_SERVED: f32 = f32::MAX;
const ALWAYS_SERVED: f32 = -1.0;
const LEVELS_FROM: u32 = 8;
const MOST_LEVELS: u32 = 0x1f;
const WIDTH_FROM: u32 = 13;
const FIRST_WITHIN_ITS_PAGE_FROM: u32 = 19;
const WORDS_OF_A_HEADING: usize = 13;
const WORDS_OF_A_GROUP: usize = 5;
const WORDS_OF_A_PAGE: usize = 2;
const WORDS_OF_A_CLUSTER: usize = 9;
const HALF_WORDS_OF_A_TRIANGLE: usize = 3;
const BYTES_OF_A_WORD: usize = 4;
const OF_A_CLUSTER: u32 = 1 << 31;
const CLUSTER_FROM: u32 = 7;

const _: () = assert!(MOST_CORNERS_OF_A_CLUSTER <= 1 << CLUSTER_FROM);
const _: () = assert!(MOST_TRIANGLES_OF_A_CLUSTER <= 1 << CLUSTER_FROM);
const _: () = assert!(CLUSTERS_OF_A_PAGE << CLUSTER_FROM <= 1 << u16::BITS);
const _: () = assert!(
    MOST_TRIANGLES_OF_A_CLUSTER * CLUSTERS_OF_A_PAGE
        <= 1 << (u32::BITS - FIRST_WITHIN_ITS_PAGE_FROM)
);

#[derive(Clone)]
pub struct Clustered {
    pub placed: Placed,
    pub indices: u32,
    pub pages: u32,
    pub clusters: u32,
}

pub struct Written {
    pub words: Vec<u8>,
    pub pages: u32,
    pub clusters: u32,
}

struct Pressed {
    least: u32,
    width: u32,
    words: Vec<u32>,
}

const fn width_of(most: u32) -> u32 {
    let width = u32::BITS - most.leading_zeros();

    if width == 0 { 1 } else { width }
}

const fn words_of_corners(corners: usize, width: u32) -> usize {
    (corners * width as usize).div_ceil(u32::BITS as usize)
}

const fn bytes_of_so_many(
    groups: usize,
    clusters: usize,
    triangles: usize,
    words_of_the_corners: usize,
) -> u64 {
    let words = WORDS_OF_A_HEADING
        + clusters * WORDS_OF_A_CLUSTER
        + groups * WORDS_OF_A_GROUP
        + clusters.div_ceil(CLUSTERS_OF_A_PAGE) * WORDS_OF_A_PAGE
        + words_of_the_corners
        + (triangles * HALF_WORDS_OF_A_TRIANGLE).div_ceil(2);

    (words * BYTES_OF_A_WORD) as u64
}

pub fn most_bytes_of_clusters(stage: &Stage) -> u64 {
    let clusters = stage.clusters as usize;
    let triangles = stage.triangles as usize;

    let corners = (triangles * 3).min(clusters * MOST_CORNERS_OF_A_CLUSTER);
    let width = width_of(stage.corners.saturating_sub(1));

    bytes_of_so_many(
        stage.groups as usize,
        clusters,
        triangles,
        words_of_corners(corners, width) + clusters,
    )
}

pub fn bytes_of_a_hierarchy(hierarchy: &Hierarchy) -> u64 {
    if hierarchy.is_empty() {
        return 0;
    }

    let words_of_the_corners = hierarchy
        .each()
        .map(|OneCluster { corners, .. }| {
            words_of_corners(corners.len(), least_and_width_of(corners).1)
        })
        .sum();

    bytes_of_so_many(
        hierarchy.groups.len(),
        hierarchy.clusters.len(),
        hierarchy.triangles.len(),
        words_of_the_corners,
    )
}

fn least_and_width_of(corners: &[u32]) -> (u32, u32) {
    let least = corners.iter().copied().min().unwrap_or_default();
    let most = corners.iter().copied().max().unwrap_or_default();

    (least, width_of(most - least))
}

impl Pressed {
    fn of(corners: &[u32]) -> Self {
        let (least, width) = least_and_width_of(corners);
        let mut words = vec![0; words_of_corners(corners.len(), width)];

        for (number, corner) in corners.iter().enumerate() {
            let bit = number * width as usize;
            let (word, shift) = (bit / u32::BITS as usize, bit as u32 % u32::BITS);
            let [low, high] = halves_of(u64::from(corner - least) << shift);

            words[word] |= low;

            if high != 0 {
                words[word + 1] |= high;
            }
        }

        Self {
            least,
            width,
            words,
        }
    }
}

const fn halves_of(wide: u64) -> [u32; 2] {
    [wide as u32, (wide >> u32::BITS) as u32]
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

fn indices_of(triangles: &[[u8; 3]], number: usize) -> impl Iterator<Item = u16> {
    let cluster = ((number % CLUSTERS_OF_A_PAGE) << CLUSTER_FROM) as u16;

    triangles
        .as_flattened()
        .iter()
        .map(move |corner| cluster | u16::from(*corner))
}

fn sphere_about(groups: &[Group], centre: Vec3) -> f32 {
    groups
        .iter()
        .map(|group| centre.distance(group.around.centre.into()) + group.around.radius)
        .fold(0.0, f32::max)
}

pub fn written(hierarchy: &Hierarchy, grid: &Grid, corners: &[u8], indices: u32) -> Written {
    let order = hierarchy.finest_first();
    let goes_into: Vec<Option<u32>> = hierarchy.each_goes_into().collect();
    let levels = levels_of(hierarchy);
    let over = reach_over(corners);
    let pages = order.len().div_ceil(CLUSTERS_OF_A_PAGE);

    let each: Vec<_> = hierarchy.each().collect();
    let in_order = || order.iter().map(|number| &each[*number as usize]);

    let boxes: Vec<_> = in_order()
        .map(|cluster| least_and_most(corners, cluster.corners))
        .collect();
    let pressed: Vec<_> = in_order()
        .map(|cluster| Pressed::of(cluster.corners))
        .collect();
    let firsts: Vec<u32> = in_order()
        .scan(0, |past, cluster| {
            let first = *past;

            *past += cluster.triangles.len() as u32;

            Some(first)
        })
        .collect();
    let numbered = in_order().zip(0..);
    let triangles: Vec<u16> = numbered
        .flat_map(|(cluster, number)| indices_of(cluster.triangles, number))
        .collect();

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

    let finest = hierarchy
        .clusters
        .iter()
        .filter(|cluster| cluster.made_by.is_none())
        .count() as u32;
    let middle = Vec3::from(grid.centre) + over.centre * grid.half;
    let radius = sphere_about(&hierarchy.groups, middle) / grid.half;

    let corners_at = WORDS_OF_A_HEADING
        + order.len() * WORDS_OF_A_CLUSTER
        + hierarchy.groups.len() * WORDS_OF_A_GROUP
        + pages * WORDS_OF_A_PAGE;
    let words_of_the_corners: usize = pressed.iter().map(|pressed| pressed.words.len()).sum();

    let triangles_at = corners_at + words_of_the_corners;

    let mut words = Vec::new();

    let mut writes = |bytes: [u8; 4]| words.extend(bytes);

    for count in [
        pages as u32,
        order.len() as u32,
        hierarchy.groups.len() as u32,
        OF_A_CLUSTER | finest << CLUSTER_FROM,
        indices,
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

    writes((triangles_at as u32).to_ne_bytes());

    let mut lies_at = corners_at;

    for (place, ((number, pressed), [least, most])) in
        order.iter().zip(&pressed).zip(&boxes).enumerate()
    {
        let number = *number as usize;
        let cluster = &hierarchy.clusters[number];
        let level = levels[number].min(MOST_LEVELS);

        let first = firsts[place];
        let first_of_its_page = firsts[place / CLUSTERS_OF_A_PAGE * CLUSTERS_OF_A_PAGE];

        let held = u32::from(cluster.triangles)
            | level << LEVELS_FROM
            | pressed.width << WIDTH_FROM
            | (first - first_of_its_page) << FIRST_WITHIN_ITS_PAGE_FROM;

        for word in [
            lies_at as u32,
            held,
            pressed.least,
            first,
            goes_into[number].unwrap_or(NONE),
            cluster.made_by.unwrap_or(NONE),
        ] {
            writes(word.to_ne_bytes());
        }

        lies_at += pressed.words.len();

        for pair in [
            [least[0], least[1]],
            [least[2], most[0]],
            [most[1], most[2]],
        ] {
            let [low, high] = pair.map(i16::to_le_bytes);

            writes([low[0], low[1], high[0], high[1]]);
        }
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

    for word in pressed.iter().flat_map(|pressed| &pressed.words) {
        writes(word.to_ne_bytes());
    }

    for pair in triangles.chunks(2) {
        let [low, high] = [0, 1].map(|half| pair.get(half).copied().unwrap_or_default());

        writes((u32::from(low) | u32::from(high) << u16::BITS).to_ne_bytes());
    }

    Written {
        words,
        pages: pages as u32,
        clusters: order.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use laurus_core::{Cluster, Corner, Grid, Group, Hierarchy, Sphere, Stage};

    use super::{
        ALWAYS_SERVED, NEVER_SERVED, NONE, OF_A_CLUSTER, Pressed, WIDTH_FROM, WORDS_OF_A_CLUSTER,
        WORDS_OF_A_GROUP, WORDS_OF_A_HEADING, WORDS_OF_A_PAGE, Written, bytes_of_a_hierarchy,
        most_bytes_of_clusters, written,
    };

    const INDICES: u32 = 9;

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

    fn in_words(written: &Written) -> Vec<u32> {
        written
            .words
            .as_chunks()
            .0
            .iter()
            .map(|word| u32::from_ne_bytes(*word))
            .collect()
    }

    fn straddling(words: &[u32], bit: usize) -> u32 {
        let [low, high] = [0, 1].map(|next| u64::from(words[bit / 32 + next]));

        ((high << 32 | low) >> (bit % 32)) as u32
    }

    fn corner_named(words: &[u32], cluster: usize, corner: u32) -> u32 {
        let from = WORDS_OF_A_HEADING + cluster * WORDS_OF_A_CLUSTER;
        let [at, held, least] = [0, 1, 2].map(|word| words[from + word]);

        let width = held >> WIDTH_FROM & 0x3f;
        let steps = straddling(&words[at as usize..], (corner * width) as usize);

        least + (steps & u32::MAX >> (32 - width))
    }

    fn triangles_named_by(words: &[u32], cluster: usize) -> Vec<[u32; 3]> {
        let from = WORDS_OF_A_HEADING + cluster * WORDS_OF_A_CLUSTER;
        let [held, first] = [1, 3].map(|word| words[from + word]);
        let triangles = &words[words[WORDS_OF_A_HEADING - 1] as usize..];

        (first..first + (held & 0xff))
            .map(|triangle| {
                [0, 1, 2].map(|corner| {
                    let half = (triangle * 3 + corner) as usize;
                    let index = triangles[half / 2] >> (half % 2 * 16) & 0xffff;

                    assert_eq!(index >> 7, cluster as u32);

                    corner_named(words, cluster, index & 0x7f)
                })
            })
            .collect()
    }

    #[test]
    fn clusters_are_written_the_finest_first_and_numbered_past_the_triangles_of_the_mesh() {
        let (grid, corners) = strip();

        let found = written(&one_made_of_two(), &grid, &corners, INDICES);
        let words = in_words(&found);

        assert_eq!((found.pages, found.clusters), (1, 3));
        assert_eq!(words[..5], [1, 3, 1, OF_A_CLUSTER | 2 << 7, INDICES]);
        assert_eq!(
            [0, 1, 2].map(|cluster| triangles_named_by(&words, cluster)),
            [vec![[1, 2, 3], [3, 2, 4]], vec![[0, 1, 2]], vec![[0, 1, 4]]]
        );

        let page = WORDS_OF_A_HEADING + 3 * WORDS_OF_A_CLUSTER + WORDS_OF_A_GROUP;
        let named = (page + WORDS_OF_A_PAGE) as u32;
        let clusters: Vec<&[u32]> = words[WORDS_OF_A_HEADING..]
            .chunks(WORDS_OF_A_CLUSTER)
            .take(3)
            .map(|cluster| &cluster[..6])
            .collect();

        assert_eq!(
            words[page..page + WORDS_OF_A_PAGE],
            [NEVER_SERVED, ALWAYS_SERVED].map(f32::to_bits)
        );
        assert_eq!(
            clusters,
            [
                [named, 2 | 2 << 13, 1, 0, 0, NONE],
                [named + 1, 1 | 2 << 13 | 2 << 19, 0, 2, 0, NONE],
                [named + 2, 1 | 1 << 8 | 3 << 13 | 3 << 19, 0, 3, NONE, 0],
            ]
        );
    }

    #[test]
    fn corners_come_back_whatever_lies_between_the_least_and_the_most_of_them() {
        for apart in [0, 1, 5, 1_000, 70_000, u32::MAX / 40] {
            let corners: Vec<u32> = (0..40).map(|corner| 3 + corner * 17 % 40 * apart).collect();

            let pressed = Pressed::of(&corners);
            let mut words = vec![0; WORDS_OF_A_HEADING + WORDS_OF_A_CLUSTER];

            words[WORDS_OF_A_HEADING] = words.len() as u32;
            words[WORDS_OF_A_HEADING + 1] = pressed.width << WIDTH_FROM;
            words[WORDS_OF_A_HEADING + 2] = pressed.least;
            words.extend(&pressed.words);
            words.push(u32::MAX);

            let back: Vec<u32> = (0..40)
                .map(|corner| corner_named(&words, 0, corner))
                .collect();

            assert_eq!(back, corners, "{apart}");
        }
    }

    #[test]
    fn a_hierarchy_takes_as_many_bytes_as_it_is_said_to_and_no_more_than_are_reckoned_without_it() {
        let (grid, corners) = strip();
        let hierarchy = one_made_of_two();

        let found = written(&hierarchy, &grid, &corners, INDICES);
        let stage = Stage {
            corners: 5,
            covers: 3,
            groups: 1,
            clusters: 3,
            triangles: 4,
            brings: None,
        };

        assert_eq!(bytes_of_a_hierarchy(&hierarchy), found.words.len() as u64);
        assert!(most_bytes_of_clusters(&stage) >= found.words.len() as u64);
        assert_eq!(bytes_of_a_hierarchy(&Hierarchy::default()), 0);
    }
}
