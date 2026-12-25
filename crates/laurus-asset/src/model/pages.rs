use std::{
    fmt,
    io::{self, Read, Seek, SeekFrom},
    mem,
    path::{Path, PathBuf},
    sync::Arc,
};

use glam::Vec3;
use laurus_core::{BYTES_OF_A_CORNER, Besides, Cluster, Group, Hierarchy, Sphere, Stage};
use rayon::prelude::*;

use super::{
    Clump, Mesh, Model, NoSuchVariant, read_levels, read_polishes, read_seepings, read_sheens,
    read_slots, read_what_each_is_said_to_be,
    skulls::{read_skulls, write_skulls},
    write_levels, write_polishes, write_seepings, write_sheens, write_slots,
    write_what_each_is_said_to_be,
};
use crate::{
    clusters::{
        adds_up, each_cluster_s, names_its_own_corners, read_cluster, sphere_about, write_cluster,
    },
    error::{Error, Result},
    files,
    packed::{Reader, Told, Writer},
    pressed::{self, pressed_not_at_all},
    rig::{read_piece, write_piece},
    stored::Kind,
};

const BYTES_OF_A_DIGEST: usize = 32;
const BYTES_OF_A_LENGTH: usize = 8;

type Digest = [u8; BYTES_OF_A_DIGEST];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
    corners: u32,
    triangles: u32,
    covers: u32,
    kept: u64,
    digest: Digest,
}

#[derive(Clone, Debug, PartialEq)]
struct Leaves {
    mesh: u32,
    reach: [[f32; 3]; 2],
    sheets: Vec<Sheet>,
}

#[derive(Clone, PartialEq)]
enum Source {
    At(PathBuf),
    Held(Arc<[u8]>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pages {
    of: Mesh,
    leaves: Leaves,
    lie_at: Vec<u64>,
    from: Source,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paged {
    pub head: Model,
    pub pages: Vec<Option<Arc<Pages>>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Begun {
    pub model: Model,
    pub pages: Vec<Option<Arc<Pages>>>,
}

pub type HowFar<'a> = &'a (dyn Fn(&Model, usize, &Pages) -> usize + Sync);

#[derive(Default)]
struct Page {
    numbers: Vec<u32>,
    corners: Vec<u8>,
    besides: Vec<u8>,
    clusters: Vec<Cluster>,
    named: Vec<u32>,
    triangles: Vec<[u8; 3]>,
    indices: Vec<u32>,
}

struct Loose {
    numbers: Vec<u32>,
    corners: Vec<u8>,
    besides: Vec<u8>,
    hierarchy: Hierarchy,
}

impl fmt::Debug for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(path) => formatter.debug_tuple("At").field(path).finish(),
            Self::Held(bytes) => formatter.debug_tuple("Held").field(&bytes.len()).finish(),
        }
    }
}

fn unreadable() -> Error {
    Error::Unreadable { kind: Kind::Model }
}

fn picked(bytes: &[u8], each: usize, numbers: &[u32]) -> Vec<u8> {
    if bytes.is_empty() {
        return Vec::new();
    }

    let mut picked = Vec::with_capacity(numbers.len() * each);

    for number in numbers {
        let from = *number as usize * each;

        picked.extend_from_slice(&bytes[from..from + each]);
    }

    picked
}

fn sorted_once(mut numbers: Vec<u32>) -> Vec<u32> {
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

fn ends_of(clumps: &[Clump]) -> Vec<u32> {
    clumps
        .iter()
        .scan(0_u32, |end, clump| {
            *end = end.saturating_add(clump.corners);

            Some(*end)
        })
        .collect()
}

fn clump_of(ends: &[u32], corner: u32) -> usize {
    ends.partition_point(|end| *end <= corner)
        .min(ends.len().saturating_sub(1))
}

impl Loose {
    fn covering(&self, ends: &[u32]) -> Vec<Vec<[u32; 3]>> {
        let mut covering = vec![Vec::new(); ends.len()];

        for cluster in self.hierarchy.each().filter(|one| one.made_by.is_none()) {
            for triangle in cluster.indices() {
                covering[clump_of(ends, triangle[0])].push(triangle);
            }
        }

        covering
    }

    fn at(&self, number: u32) -> Option<usize> {
        self.numbers.binary_search(&number).ok()
    }

    fn joined(self, of: &Mesh, pages: Vec<u32>) -> Option<Mesh> {
        let ends = ends_of(&of.clumps);

        let mut laid: Vec<u32> = Vec::with_capacity(self.numbers.len());
        let mut lies_at: Vec<Option<u32>> = vec![None; self.numbers.len()];
        let mut indices = Vec::new();
        let mut clumps: Vec<Clump> = Vec::new();

        for (number, triangles) in self.covering(&ends).into_iter().enumerate() {
            if triangles.is_empty() {
                continue;
            }

            let own = sorted_once(triangles.as_flattened().to_vec());
            let first = laid.len() as u32;

            for (corner, at) in own.iter().zip(first..) {
                let is_its_own = clump_of(&ends, *corner) == number;
                let held = &mut lies_at[self.at(*corner)?];

                if held.is_none() || is_its_own {
                    *held = Some(at);
                }

                laid.push(*corner);
            }

            for corner in triangles.as_flattened() {
                indices.push(first + own.binary_search(corner).ok()? as u32);
            }

            clumps.push(Clump {
                corners: own.len() as u32,
                indices: triangles.len() as u32 * 3,
            });
        }

        let mut left_over = 0;

        for (number, at) in self.numbers.iter().zip(&mut lies_at) {
            if at.is_none() {
                *at = Some(laid.len() as u32);
                laid.push(*number);
                left_over += 1;
            }
        }

        clumps.last_mut()?.corners += left_over;

        let picked_from: Vec<u32> = laid
            .iter()
            .map(|number| self.at(*number).map(|at| at as u32))
            .collect::<Option<_>>()?;
        let named = self
            .hierarchy
            .corners
            .iter()
            .map(|corner| lies_at[self.at(*corner)?])
            .collect::<Option<Vec<u32>>>()?;
        let what = of.besides.what;

        Some(Mesh {
            grid: of.grid,
            corners: picked(&self.corners, BYTES_OF_A_CORNER, &picked_from),
            indices,
            material: of.material,
            holds: Vec::new(),
            besides: Besides {
                what,
                bytes: picked(&self.besides, what.bytes_a_corner(), &picked_from),
            },
            clumps,
            hierarchy: Hierarchy {
                corners: named,
                ..self.hierarchy
            },
            pages,
            morphs: Vec::new(),
        })
    }
}

impl Page {
    fn written(&self, of: &Mesh) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.indices(&self.numbers, Told::Sequence);
        writer.stream(
            &self.corners,
            Told::Attributes {
                stride: BYTES_OF_A_CORNER as u8,
            },
        );
        writer.stream(
            &self.besides,
            Told::Attributes {
                stride: of.besides.what.bytes_a_corner() as u8,
            },
        );
        writer.each(&self.clusters, write_cluster);
        writer.indices(&self.named, Told::Sequence);
        writer.stream(
            self.triangles.as_flattened(),
            Told::Clusters {
                each: each_cluster_s(&self.clusters),
            },
        );
        writer.indices(&self.indices, Told::Triangles);

        let (whole, streams) = writer.with_its_streams();

        pressed::pressed(&whole, &streams)
    }

    fn read(kept: &[u8]) -> Result<Self> {
        let whole = pressed::unpressed(Kind::Model, kept)?;
        let mut reader = Reader::new(Kind::Model, &whole);

        let page = Self {
            numbers: reader.numbers()?,
            corners: reader.bytes()?.to_vec(),
            besides: reader.bytes()?.to_vec(),
            clusters: reader.each(read_cluster)?,
            named: reader.numbers()?,
            triangles: reader.triplets()?,
            indices: reader.numbers()?,
        };

        reader.end()?;

        Ok(page)
    }

    fn is_as_said(&self, sheet: &Sheet, of: &Mesh) -> bool {
        let corners = self.numbers.len();

        corners == sheet.corners as usize
            && self.triangles.len() == sheet.triangles as usize
            && self.corners.len() == corners * BYTES_OF_A_CORNER
            && self.besides.len() == corners * of.besides.what.bytes_a_corner()
    }
}

impl Mesh {
    pub const fn count_of_pages(&self) -> usize {
        self.pages.len() + 1
    }

    fn groups_of(&self, pages: usize) -> u32 {
        match pages.checked_sub(1) {
            Some(last) => self
                .pages
                .get(last)
                .copied()
                .unwrap_or(self.hierarchy.groups.len() as u32),
            None => 0,
        }
    }

    pub(super) fn pages_are_sound(&self) -> bool {
        self.pages.is_empty()
            || (self.pages.windows(2).all(|pair| pair[0] < pair[1])
                && self
                    .pages
                    .last()
                    .is_some_and(|last| (*last as usize) < self.hierarchy.groups.len()))
    }

    #[must_use]
    pub fn begun_with(&self, pages: usize) -> Self {
        if pages >= self.count_of_pages() {
            return self.clone();
        }

        let hierarchy = self.hierarchy.begun_with(self.groups_of(pages.max(1)));
        let numbers = sorted_once(hierarchy.corners.clone());
        let what = self.besides.what;

        Loose {
            corners: picked(&self.corners, BYTES_OF_A_CORNER, &numbers),
            besides: picked(&self.besides.bytes, what.bytes_a_corner(), &numbers),
            numbers,
            hierarchy,
        }
        .joined(self, self.pages[..pages.max(1) - 1].to_vec())
        .unwrap_or_else(|| self.clone())
    }

    fn reach(&self) -> [[f32; 3]; 2] {
        let mut reach = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

        for corner in self.corners.as_chunks::<BYTES_OF_A_CORNER>().0 {
            let place = self.grid.unpacked(corner).position;

            for axis in 0..3 {
                reach[0][axis] = reach[0][axis].min(place[axis]);
                reach[1][axis] = reach[1][axis].max(place[axis]);
            }
        }

        reach
    }

    fn cut_up(&self) -> Vec<Page> {
        let mut is_taken = vec![false; self.corners.len() / BYTES_OF_A_CORNER];
        let mut clusters = &self.hierarchy.clusters[..];
        let mut named = &self.hierarchy.corners[..];
        let mut triangles = &self.hierarchy.triangles[..];
        let mut groups = 0;

        (1..=self.count_of_pages())
            .map(|page| {
                let is_last = page == self.count_of_pages();
                let until = self.groups_of(page);

                let topmost = if page == 1 { self.hierarchy.topmost } else { 0 };
                let count = topmost
                    + self.hierarchy.groups[groups as usize..until as usize]
                        .iter()
                        .map(|group| group.clusters)
                        .sum::<u32>();
                let own = clusters.split_off(..count as usize).unwrap_or_default();
                let summed =
                    |of: fn(&Cluster) -> u8| own.iter().map(|one| usize::from(of(one))).sum();

                let own_named = named
                    .split_off(..summed(|one| one.corners))
                    .unwrap_or_default();
                let own_triangles = triangles
                    .split_off(..summed(|one| one.triangles))
                    .unwrap_or_default();

                groups = until;

                let numbers = if is_last {
                    (0..)
                        .zip(&is_taken)
                        .filter(|(_, is_taken)| !**is_taken)
                        .map(|(corner, _)| corner)
                        .collect()
                } else {
                    let mut numbers = sorted_once(own_named.to_vec());

                    numbers.retain(|corner| !is_taken[*corner as usize]);

                    numbers
                };

                for corner in &numbers {
                    is_taken[*corner as usize] = true;
                }

                Page {
                    corners: picked(&self.corners, BYTES_OF_A_CORNER, &numbers),
                    besides: picked(
                        &self.besides.bytes,
                        self.besides.what.bytes_a_corner(),
                        &numbers,
                    ),
                    numbers,
                    clusters: own.to_vec(),
                    named: own_named.to_vec(),
                    triangles: own_triangles.to_vec(),
                    indices: if is_last {
                        self.indices.clone()
                    } else {
                        Vec::new()
                    },
                }
            })
            .collect()
    }

    fn triangles_covering(&self, pages: usize) -> u32 {
        let groups = self.groups_of(pages);
        let clusters = self.hierarchy.topmost
            + self.hierarchy.groups[..groups as usize]
                .iter()
                .map(|group| group.clusters)
                .sum::<u32>();

        self.hierarchy.clusters[..clusters as usize]
            .iter()
            .filter(|cluster| cluster.made_by.is_none_or(|group| group >= groups))
            .map(|cluster| u32::from(cluster.triangles))
            .sum()
    }

    fn is_empty_but_for_its_groups(&self) -> bool {
        *self == self.emptied()
    }

    fn emptied(&self) -> Self {
        Self {
            grid: self.grid,
            corners: Vec::new(),
            indices: Vec::new(),
            material: self.material,
            holds: Vec::new(),
            besides: Besides {
                what: self.besides.what,
                bytes: Vec::new(),
            },
            clumps: self.clumps.clone(),
            hierarchy: Hierarchy {
                topmost: self.hierarchy.topmost,
                groups: self.hierarchy.groups.clone(),
                ..Hierarchy::default()
            },
            pages: self.pages.clone(),
            morphs: Vec::new(),
        }
    }

    fn joined_from(&self, pages: Vec<Page>) -> Option<Self> {
        if self.clumps.is_empty() {
            return None;
        }

        if pages.len() == self.count_of_pages() {
            return self.made_whole_from(pages);
        }

        let mut order: Vec<(u32, usize, usize)> = pages
            .iter()
            .enumerate()
            .flat_map(|(page, held)| {
                held.numbers
                    .iter()
                    .enumerate()
                    .map(move |(at, number)| (*number, page, at))
            })
            .collect();

        order.sort_unstable();

        let comes_twice = order.windows(2).any(|pair| pair[0].0 == pair[1].0);

        if comes_twice {
            return None;
        }

        let taken = |of: fn(&Page) -> &[u8], each: usize| -> Vec<u8> {
            if each == 0 {
                return Vec::new();
            }

            order
                .iter()
                .flat_map(|(_, page, at)| &of(&pages[*page])[at * each..(at + 1) * each])
                .copied()
                .collect()
        };
        let corners = taken(|page| &page.corners, BYTES_OF_A_CORNER);
        let besides = taken(|page| &page.besides, self.besides.what.bytes_a_corner());

        let begun = self.pages[..pages.len() - 1].to_vec();
        let groups = self.groups_of(pages.len());
        let mut hierarchy = self.hierarchy_of(pages, groups)?;

        for cluster in &mut hierarchy.clusters {
            cluster.made_by = cluster.made_by.filter(|group| *group < groups);
        }

        Loose {
            numbers: order.iter().map(|(number, ..)| *number).collect(),
            corners,
            besides,
            hierarchy,
        }
        .joined(self, begun)
    }

    fn hierarchy_of(&self, pages: Vec<Page>, groups: u32) -> Option<Hierarchy> {
        let mut hierarchy = Hierarchy {
            topmost: self.hierarchy.topmost,
            groups: self.hierarchy.groups[..groups as usize].to_vec(),
            ..Hierarchy::default()
        };

        for page in pages {
            hierarchy.clusters.extend(page.clusters);
            hierarchy.corners.extend(page.named);
            hierarchy.triangles.extend(page.triangles);
        }

        (adds_up(&hierarchy) && names_its_own_corners(&hierarchy)).then_some(hierarchy)
    }

    fn made_whole_from(&self, mut pages: Vec<Page>) -> Option<Self> {
        let count: usize = pages.iter().map(|page| page.numbers.len()).sum();
        let each = self.besides.what.bytes_a_corner();
        let mut corners = vec![0; count * BYTES_OF_A_CORNER];

        let mut besides = vec![0; count * each];
        let mut is_taken = vec![false; count];

        for page in &pages {
            for (at, number) in page.numbers.iter().enumerate() {
                let to = *number as usize;

                if mem::replace(is_taken.get_mut(to)?, true) {
                    return None;
                }

                corners[to * BYTES_OF_A_CORNER..][..BYTES_OF_A_CORNER]
                    .copy_from_slice(&page.corners[at * BYTES_OF_A_CORNER..][..BYTES_OF_A_CORNER]);
                besides[to * each..][..each].copy_from_slice(&page.besides[at * each..][..each]);
            }
        }

        Some(Self {
            corners,
            indices: mem::take(&mut pages.last_mut()?.indices),
            besides: Besides {
                what: self.besides.what,
                bytes: besides,
            },
            hierarchy: self.hierarchy_of(pages, self.hierarchy.groups.len() as u32)?,
            ..self.emptied()
        })
    }
}

fn write_leaves(writer: &mut Writer, leaves: &Leaves) {
    writer.number(leaves.mesh);
    writer.floats(leaves.reach.as_flattened());
    writer.each(&leaves.sheets, |writer, sheet| {
        writer.number(sheet.corners);
        writer.number(sheet.triangles);
        writer.number(sheet.covers);
        writer.long(sheet.kept);
        writer.fixed(&sheet.digest);
    });
}

fn read_leaves(reader: &mut Reader<'_>) -> Result<Leaves> {
    Ok(Leaves {
        mesh: reader.number()?,
        reach: [reader.floats()?, reader.floats()?],
        sheets: reader.each(|reader| {
            Ok(Sheet {
                corners: reader.number()?,
                triangles: reader.number()?,
                covers: reader.number()?,
                kept: reader.long()?,
                digest: reader.array()?,
            })
        })?,
    })
}

fn sealed(head: &[u8]) -> Vec<u8> {
    let mut sealed = (head.len() as u64).to_le_bytes().to_vec();

    sealed.extend_from_slice(head);

    let digest = blake3::hash(&sealed);

    sealed.extend_from_slice(digest.as_bytes());
    sealed
}

const fn bytes_of_a_sealed(head: u64) -> u64 {
    head + (BYTES_OF_A_LENGTH + BYTES_OF_A_DIGEST) as u64
}

pub fn with_no_pages(before: &[u8]) -> Result<Vec<u8>> {
    const NO_MESH_IS_IN_PAGES: u32 = 0;
    const NO_ALTERNATE_IS_IN_PAGES: u32 = 0;
    const NO_PAGE_IS_KEPT_APART: u32 = 0;

    let mut head = pressed::unpressed(Kind::Model, before)?;

    for nothing in [
        NO_MESH_IS_IN_PAGES,
        NO_ALTERNATE_IS_IN_PAGES,
        NO_PAGE_IS_KEPT_APART,
    ] {
        head.extend_from_slice(&nothing.to_le_bytes());
    }

    Ok(sealed(&pressed_not_at_all(&head)))
}

fn with_none_of(what: u32, before: &[u8]) -> Result<Vec<u8>> {
    let head = head_in(before)?;
    let (_, pages) = before
        .split_at_checked(bytes_of_a_sealed(head.len() as u64) as usize)
        .ok_or_else(unreadable)?;

    let mut head = pressed::unpressed(Kind::Model, head)?;

    head.extend_from_slice(&what.to_le_bytes());

    Ok([&sealed(&pressed_not_at_all(&head)), pages].concat())
}

pub fn with_nothing_said_of_their_stuff(before: &[u8]) -> Result<Vec<u8>> {
    const NO_MATERIAL_IS_SAID_TO_BE_ANYTHING: u32 = 0;

    with_none_of(NO_MATERIAL_IS_SAID_TO_BE_ANYTHING, before)
}

pub fn with_no_slot_named(before: &[u8]) -> Result<Vec<u8>> {
    const NO_SLOT_IS_NAMED: u32 = 0;

    with_none_of(NO_SLOT_IS_NAMED, before)
}

pub fn with_no_piece_that_breaks_further(before: &[u8]) -> Result<Vec<u8>> {
    const NO_PIECE_BREAKS_FURTHER: u32 = 0;

    with_none_of(NO_PIECE_BREAKS_FURTHER, before)
}

pub fn with_no_sheen(before: &[u8]) -> Result<Vec<u8>> {
    const NO_MATERIAL_HAS_A_SHEEN: u32 = 0;

    with_none_of(NO_MATERIAL_HAS_A_SHEEN, before)
}

pub fn with_nothing_that_seeps(before: &[u8]) -> Result<Vec<u8>> {
    const LIGHT_SEEPS_IN_NO_MATERIAL: u32 = 0;

    with_none_of(LIGHT_SEEPS_IN_NO_MATERIAL, before)
}

pub fn with_nothing_polished(before: &[u8]) -> Result<Vec<u8>> {
    const NO_MATERIAL_HAS_A_COAT_OR_A_GRAIN: u32 = 0;

    with_none_of(NO_MATERIAL_HAS_A_COAT_OR_A_GRAIN, before)
}

pub fn with_no_head_measured(before: &[u8]) -> Result<Vec<u8>> {
    const NO_HEAD_IS_MEASURED: u32 = 0;

    with_none_of(NO_HEAD_IS_MEASURED, before)
}

pub fn with_no_piece_that_is_cut_out(before: &[u8]) -> Result<Vec<u8>> {
    const NO_PIECE_IS_CUT_OUT: u32 = 0;

    with_none_of(NO_PIECE_IS_CUT_OUT, before)
}

fn all_first_then_each<T: Copy>(of: &[Vec<T>]) -> Vec<(usize, usize, T)> {
    let first = of
        .iter()
        .enumerate()
        .filter_map(|(mesh, pages)| Some((mesh, 0, *pages.first()?)));
    let rest = of.iter().enumerate().flat_map(|(mesh, pages)| {
        pages
            .iter()
            .enumerate()
            .skip(1)
            .map(move |(page, one)| (mesh, page, *one))
    });

    first.chain(rest).collect()
}

impl Model {
    fn all_meshes(&self) -> impl Iterator<Item = &Mesh> {
        self.meshes.iter().chain(&self.alternates)
    }

    fn mesh_numbered(&mut self, number: usize) -> Option<&mut Mesh> {
        let own = self.meshes.len();

        match number.checked_sub(own) {
            None => self.meshes.get_mut(number),
            Some(alternate) => self.alternates.get_mut(alternate),
        }
    }

    pub fn pressed(&self) -> Vec<u8> {
        let one_or_emptied = |mesh: &Mesh| {
            if mesh.pages.is_empty() {
                mesh.clone()
            } else {
                mesh.emptied()
            }
        };

        let head = Self {
            textures: self.textures.clone(),
            edged: self.edged.clone(),
            materials: self.materials.clone(),
            slots: self.slots.clone(),
            meshes: self.meshes.iter().map(one_or_emptied).collect(),
            placings: self.placings.clone(),
            chips: self.chips.clone(),
            lamps: self.lamps.clone(),
            views: self.views.clone(),
            rig: Arc::clone(&self.rig),
            variants: self.variants.clone(),
            alternates: self.alternates.iter().map(one_or_emptied).collect(),
        };
        let in_pages: Vec<(u32, &Mesh)> = (0..)
            .zip(self.all_meshes())
            .filter(|(_, mesh)| !mesh.pages.is_empty())
            .collect();
        let each: Vec<(Leaves, Vec<Vec<u8>>)> = in_pages
            .par_iter()
            .map(|(number, mesh)| {
                let pages = mesh.cut_up();
                let kept: Vec<Vec<u8>> = pages.iter().map(|page| page.written(mesh)).collect();
                let sheets = pages
                    .iter()
                    .zip(&kept)
                    .zip(1..)
                    .map(|((page, kept), pages)| Sheet {
                        corners: page.numbers.len() as u32,
                        triangles: page.triangles.len() as u32,
                        covers: mesh.triangles_covering(pages),
                        kept: kept.len() as u64,
                        digest: *blake3::hash(kept).as_bytes(),
                    })
                    .collect();
                let leaves = Leaves {
                    mesh: *number,
                    reach: mesh.reach(),
                    sheets,
                };

                (leaves, kept)
            })
            .collect();

        let mut writer = head.written();

        writer.each(&each, |writer, (leaves, _)| write_leaves(writer, leaves));
        write_what_each_is_said_to_be(&mut writer, &self.materials);
        write_slots(&mut writer, &self.slots);
        write_levels(&mut writer, &self.chips);
        write_sheens(&mut writer, &self.materials);
        write_seepings(&mut writer, &self.materials);
        write_polishes(&mut writer, &self.materials);
        write_skulls(&mut writer, &self.rig.skulls);
        writer.each(&self.rig.pieces, write_piece);

        let (whole, streams) = writer.with_its_streams();

        let mut stored = sealed(&pressed::pressed(&whole, &streams));
        let kept: Vec<Vec<&[u8]>> = each
            .iter()
            .map(|(_, kept)| kept.iter().map(Vec::as_slice).collect())
            .collect();

        for (_, _, page) in all_first_then_each(&kept) {
            stored.extend_from_slice(page);
        }

        stored
    }

    pub fn unpressed(bytes: &[u8]) -> Result<Self> {
        Paged::held(bytes)?.whole()
    }
}

impl Pages {
    pub fn count(&self) -> usize {
        self.leaves.sheets.len()
    }

    pub const fn clumps(&self) -> usize {
        self.of.clumps.len()
    }

    pub const fn reach(&self) -> [[f32; 3]; 2] {
        self.leaves.reach
    }

    pub fn stages(&self) -> Vec<Stage> {
        let groups = &self.of.hierarchy.groups;
        let mut stage = Stage {
            corners: 0,
            covers: 0,
            groups: 0,
            clusters: self.of.hierarchy.topmost,
            triangles: 0,
            brings: None,
        };

        self.leaves
            .sheets
            .iter()
            .zip(1..)
            .map(|(sheet, pages)| {
                let until = self.of.groups_of(pages);
                let own = &groups[stage.groups as usize..until as usize];

                stage = Stage {
                    corners: stage.corners.saturating_add(sheet.corners),
                    covers: sheet.covers,
                    groups: until,
                    clusters: own.iter().fold(stage.clusters, |all, group| {
                        all.saturating_add(group.clusters)
                    }),
                    triangles: stage.triangles.saturating_add(sheet.triangles),
                    brings: (pages > 1).then(|| Group {
                        around: about_all(own),
                        error: own.iter().map(|group| group.error).fold(0.0, f32::max),
                        clusters: 0,
                    }),
                };

                stage
            })
            .collect()
    }

    pub fn count_off_by_at_most(&self, error: f32) -> usize {
        let off = |group: &Group| group.error > error;
        let groups = &self.of.hierarchy.groups;

        let needed = groups
            .iter()
            .rposition(off)
            .map_or(0, |last| last as u32 + 1);

        self.of.pages.partition_point(|groups| *groups < needed) + 1
    }

    pub fn begun_with(&self, pages: usize) -> Result<Mesh> {
        let pages = pages.clamp(1, self.count());
        let mut kept = Vec::with_capacity(pages);

        match &self.from {
            Source::Held(bytes) => {
                for page in 0..pages {
                    let from = usize::try_from(self.lie_at[page]).map_err(|_| unreadable())?;
                    let length = self.leaves.sheets[page].kept as usize;

                    kept.push(
                        bytes
                            .get(from..)
                            .and_then(|rest| rest.get(..length))
                            .ok_or_else(unreadable)?
                            .to_vec(),
                    );
                }
            }

            Source::At(path) => {
                kept = self
                    .read_from(path, pages)
                    .map_err(|source| Error::Reading {
                        path: path.clone(),
                        source,
                    })?;
            }
        }

        self.made_of(&kept).ok_or_else(|| match &self.from {
            Source::At(path) => Error::Damaged { path: path.clone() },
            Source::Held(_) => unreadable(),
        })
    }

    fn read_from(&self, path: &Path, pages: usize) -> io::Result<Vec<Vec<u8>>> {
        let mut file = files::opened(path)?;
        let mut stands_at = None;

        (0..pages)
            .map(|page| {
                let from = self.lie_at[page];
                let mut kept = vec![0; self.leaves.sheets[page].kept as usize];

                if stands_at != Some(from) {
                    file.seek(SeekFrom::Start(from))?;
                }

                file.read_exact(&mut kept)?;
                stands_at = Some(from + kept.len() as u64);

                Ok(kept)
            })
            .collect()
    }

    fn made_of(&self, kept: &[Vec<u8>]) -> Option<Mesh> {
        let sheets = &self.leaves.sheets;

        let pages = kept
            .iter()
            .zip(sheets)
            .map(|(kept, sheet)| {
                if *blake3::hash(kept).as_bytes() != sheet.digest {
                    return None;
                }

                Page::read(kept)
                    .ok()
                    .filter(|page| page.is_as_said(sheet, &self.of))
            })
            .collect::<Option<Vec<Page>>>()?;

        self.of
            .joined_from(pages)
            .filter(|mesh| mesh.is_whole())
            .filter(|mesh| mesh.triangles() == sheets[kept.len() - 1].covers as usize)
    }
}

fn about_all(groups: &[Group]) -> Sphere {
    let within: Vec<_> = groups
        .iter()
        .map(|group| {
            (
                Vec3::from(group.around.centre).as_dvec3(),
                f64::from(group.around.radius),
            )
        })
        .collect();

    sphere_about(&within)
}

impl Begun {
    pub fn of_a_whole(model: Model) -> Self {
        let pages = vec![None; model.all_meshes().count()];

        Self { model, pages }
    }

    pub fn wears(&mut self, variant: &str) -> std::result::Result<(), NoSuchVariant> {
        let own = self.model.meshes.len();
        let worn: Vec<(usize, usize)> = self
            .model
            .variants
            .iter()
            .find(|one| one.name == variant)
            .into_iter()
            .flat_map(|one| &one.worn)
            .filter_map(|worn| Some((worn.mesh as usize, own + worn.instead? as usize)))
            .collect();

        self.model.wears(variant)?;

        for (mesh, instead) in worn {
            self.pages[mesh] = self.pages[instead].clone();
        }

        self.pages.truncate(own);

        Ok(())
    }
}

impl Paged {
    pub fn of_a_whole(head: Model) -> Self {
        let pages = vec![None; head.all_meshes().count()];

        Self { head, pages }
    }

    fn held(bytes: &[u8]) -> Result<Self> {
        let held: Arc<[u8]> = bytes.into();
        let head = head_in(bytes)?;
        let from = bytes_of_a_sealed(head.len() as u64);

        Self::opened(head, from, bytes.len() as u64, &Source::Held(held))
    }

    pub fn read(path: &Path, from: u64, bytes: u64) -> io::Result<Result<Self>> {
        let mut file = files::opened(path)?;
        let mut length = [0; BYTES_OF_A_LENGTH];

        file.seek(SeekFrom::Start(from))?;
        file.read_exact(&mut length)?;

        let head = u64::from_le_bytes(length);

        if head > bytes.saturating_sub(bytes_of_a_sealed(0)) {
            return Ok(Err(unreadable()));
        }

        let mut sealed = length.to_vec();

        sealed.resize(bytes_of_a_sealed(head) as usize, 0);
        file.read_exact(&mut sealed[BYTES_OF_A_LENGTH..])?;

        Ok(head_in(&sealed).and_then(|head| {
            Self::opened(
                head,
                from + sealed.len() as u64,
                from + bytes,
                &Source::At(path.to_owned()),
            )
        }))
    }

    fn opened(head: &[u8], from: u64, end: u64, source: &Source) -> Result<Self> {
        let whole = pressed::unpressed(Kind::Model, head)?;
        let mut reader = Reader::new(Kind::Model, &whole);

        let mut head = Model::read(&mut reader)?;
        let leaves = reader.each(read_leaves)?;

        read_what_each_is_said_to_be(&mut reader, &mut head.materials)?;
        head.slots = read_slots(&mut reader)?;
        read_levels(&mut reader, &mut head.chips)?;
        read_sheens(&mut reader, &mut head.materials)?;
        read_seepings(&mut reader, &mut head.materials)?;
        read_polishes(&mut reader, &mut head.materials)?;
        Arc::make_mut(&mut head.rig).skulls = read_skulls(&mut reader)?;
        Arc::make_mut(&mut head.rig).pieces = reader.each(read_piece)?;
        reader.end()?;

        let mut pages: Vec<Option<Arc<Pages>>> = vec![None; head.all_meshes().count()];
        let kept: Vec<Vec<u64>> = leaves
            .iter()
            .map(|leaves| leaves.sheets.iter().map(|sheet| sheet.kept).collect())
            .collect();
        let mut lie_at = kept.clone();
        let mut at = from;

        for (mesh, page, bytes) in all_first_then_each(&kept) {
            lie_at[mesh][page] = at;
            at = at.checked_add(bytes).ok_or_else(unreadable)?;
        }

        if at != end {
            return Err(unreadable());
        }

        for (leaves, lie_at) in leaves.into_iter().zip(lie_at) {
            let number = leaves.mesh as usize;
            let mesh = head.mesh_numbered(number).ok_or_else(unreadable)?;

            let is_sound = pages[number].is_none()
                && !mesh.pages.is_empty()
                && mesh.pages_are_sound()
                && mesh.count_of_pages() == leaves.sheets.len()
                && mesh.is_empty_but_for_its_groups();

            if !is_sound {
                return Err(unreadable());
            }

            pages[number] = Some(Arc::new(Pages {
                of: mesh.clone(),
                leaves,
                lie_at,
                from: source.clone(),
            }));
        }

        Ok(Self { head, pages })
    }

    pub fn begun(&self, how_far: HowFar<'_>) -> Result<Model> {
        let mut model = self.head.clone();
        let made = self
            .pages
            .par_iter()
            .enumerate()
            .filter_map(|(number, pages)| {
                let pages = pages.as_ref()?;

                Some(
                    pages
                        .begun_with(how_far(&self.head, number, pages))
                        .map(|mesh| (number, mesh)),
                )
            })
            .collect::<Result<Vec<_>>>()?;

        for (number, mesh) in made {
            if let Some(emptied) = model.mesh_numbered(number) {
                *emptied = mesh;
            }
        }

        if model.is_whole() {
            Ok(model)
        } else {
            Err(unreadable())
        }
    }

    pub fn whole(&self) -> Result<Model> {
        self.begun(&|_, _, pages| pages.count())
    }
}

fn head_in(bytes: &[u8]) -> Result<&[u8]> {
    let (length, rest) = bytes.split_first_chunk().ok_or_else(unreadable)?;
    let length = usize::try_from(u64::from_le_bytes(*length)).map_err(|_| unreadable())?;

    let (head, rest) = rest.split_at_checked(length).ok_or_else(unreadable)?;
    let digest = rest
        .first_chunk::<BYTES_OF_A_DIGEST>()
        .ok_or_else(unreadable)?;

    if blake3::hash(&bytes[..BYTES_OF_A_LENGTH + length]) == *digest {
        Ok(head)
    } else {
        Err(unreadable())
    }
}

#[cfg(test)]
pub mod tests;
