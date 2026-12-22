use std::iter;

pub const MOST_CORNERS_OF_A_CLUSTER: usize = 128;
pub const MOST_TRIANGLES_OF_A_CLUSTER: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sphere {
    pub centre: [f32; 3],
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub corners: u32,
    pub covers: u32,
    pub groups: u32,
    pub clusters: u32,
    pub triangles: u32,
    pub brings: Option<Group>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group {
    pub around: Sphere,
    pub error: f32,
    pub clusters: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cluster {
    pub made_by: Option<u32>,
    pub corners: u8,
    pub triangles: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hierarchy {
    pub topmost: u32,
    pub groups: Vec<Group>,
    pub clusters: Vec<Cluster>,
    pub corners: Vec<u32>,
    pub triangles: Vec<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneCluster<'a> {
    pub corners: &'a [u32],
    pub triangles: &'a [[u8; 3]],
    pub made_by: Option<&'a Group>,
    pub goes_into: Option<&'a Group>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub from: [f32; 3],
    pub told_apart_a_metre_away: f32,
}

fn apart(one: [f32; 3], other: [f32; 3]) -> f32 {
    let [x, y, z] = [0, 1, 2].map(|axis| one[axis] - other[axis]);

    (x * x + y * y + z * z).sqrt()
}

impl Seen {
    pub fn by_an_eye(from: [f32; 3], vertical_field: f32, pixels_high: f32, pixels: f32) -> Self {
        let pixels_of_a_metre = pixels_high * 0.5 / (vertical_field * 0.5).tan();

        Self {
            from,
            told_apart_a_metre_away: pixels / pixels_of_a_metre,
        }
    }

    pub fn is_served_by(&self, group: &Group) -> bool {
        let Sphere { centre, radius } = group.around;

        let away = apart(centre, self.from) - radius;

        group.error <= self.told_apart_a_metre_away * away.max(0.0)
    }
}

impl OneCluster<'_> {
    pub fn is_drawn(&self, seen: &Seen) -> bool {
        self.made_by.is_none_or(|group| seen.is_served_by(group))
            && self.goes_into.is_none_or(|group| !seen.is_served_by(group))
    }

    pub fn indices(&self) -> impl Iterator<Item = [u32; 3]> {
        self.triangles
            .iter()
            .map(|triangle| triangle.map(|corner| self.corners[usize::from(corner)]))
    }
}

impl Hierarchy {
    pub const fn is_empty(&self) -> bool {
        self.clusters.is_empty()
    }

    pub fn runs(&self) -> impl Iterator<Item = (Option<u32>, u32)> {
        let of_the_groups = (0..).zip(&self.groups);

        iter::once((None, self.topmost))
            .chain(of_the_groups.map(|(number, group)| (Some(number), group.clusters)))
    }

    pub fn each_goes_into(&self) -> impl Iterator<Item = Option<u32>> {
        self.runs()
            .flat_map(|(group, clusters)| iter::repeat_n(group, clusters as usize))
    }

    pub fn each(&self) -> impl Iterator<Item = OneCluster<'_>> {
        let group = |number: Option<u32>| number.map(|number| &self.groups[number as usize]);
        let mut corners = &self.corners[..];
        let mut triangles = &self.triangles[..];

        self.clusters
            .iter()
            .zip(self.each_goes_into())
            .map(move |(cluster, goes_into)| {
                let (own_corners, other_corners) = corners.split_at(cluster.corners.into());
                let (own_triangles, other_triangles) = triangles.split_at(cluster.triangles.into());

                corners = other_corners;
                triangles = other_triangles;

                OneCluster {
                    corners: own_corners,
                    triangles: own_triangles,
                    made_by: group(cluster.made_by),
                    goes_into: group(goes_into),
                }
            })
    }

    pub fn finest_first(&self) -> Vec<u32> {
        let is_finest = |number: &u32| self.clusters[*number as usize].made_by.is_none();
        let from_the_finest = || (0..self.clusters.len() as u32).rev();

        from_the_finest()
            .filter(is_finest)
            .chain(from_the_finest().filter(|number| !is_finest(number)))
            .collect()
    }

    #[must_use]
    pub fn begun_with(&self, groups: u32) -> Self {
        let groups = &self.groups[..self.groups.len().min(groups as usize)];
        let begun = groups.len() as u32;
        let clusters = self.topmost + groups.iter().map(|group| group.clusters).sum::<u32>();
        let clusters = &self.clusters[..clusters as usize];

        let summed = |of: fn(&Cluster) -> u8| -> usize {
            clusters
                .iter()
                .map(|cluster| usize::from(of(cluster)))
                .sum()
        };

        Self {
            topmost: self.topmost,
            groups: groups.to_vec(),
            clusters: clusters
                .iter()
                .map(|cluster| Cluster {
                    made_by: cluster.made_by.filter(|group| *group < begun),
                    ..*cluster
                })
                .collect(),
            corners: self.corners[..summed(|cluster| cluster.corners)].to_vec(),
            triangles: self.triangles[..summed(|cluster| cluster.triangles)].to_vec(),
        }
    }

    pub fn triangles_at_the_coarsest(&self) -> u64 {
        self.clusters[..self.topmost as usize]
            .iter()
            .map(|cluster| u64::from(cluster.triangles))
            .sum()
    }

    pub fn off_by_at_most(&self, error: f32) -> impl Iterator<Item = OneCluster<'_>> {
        self.each().filter(move |cluster| {
            cluster.made_by.is_none_or(|group| group.error <= error)
                && cluster.goes_into.is_none_or(|group| group.error > error)
        })
    }

    pub fn cut<'a>(&'a self, seen: &'a Seen) -> impl Iterator<Item = OneCluster<'a>> {
        self.each().filter(|cluster| cluster.is_drawn(seen))
    }
}
