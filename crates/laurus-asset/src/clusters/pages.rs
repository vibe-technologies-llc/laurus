use laurus_core::{Cluster, Hierarchy, OneCluster};

const FEWEST_TRIANGLES_BEGUN_WITH: u64 = 512;
const TIMES_FINER_A_PAGE: u64 = 2;
const LEAST_GAINED_BY_A_PAGE: u64 = 4;

fn triangles_gained(hierarchy: &Hierarchy) -> Vec<u64> {
    let mut gained = vec![0_u64; hierarchy.groups.len()];

    for (cluster, goes_into) in hierarchy.clusters.iter().zip(hierarchy.each_goes_into()) {
        if let Some(group) = goes_into {
            gained[group as usize] += u64::from(cluster.triangles);
        }
    }

    for cluster in &hierarchy.clusters {
        if let Some(group) = cluster.made_by {
            let gained = &mut gained[group as usize];

            *gained = gained.saturating_sub(cluster.triangles.into());
        }
    }

    gained
}

fn cut_into_pages(hierarchy: &Hierarchy, order: &[u32]) -> Vec<u32> {
    let gained = triangles_gained(hierarchy);
    let mut pages = Vec::new();
    let mut covers = hierarchy.triangles_at_the_coarsest();

    let mut most = covers.max(FEWEST_TRIANGLES_BEGUN_WITH);
    let mut covered = covers;

    for (group, number) in order.iter().zip(0..) {
        let after = covers + gained[*group as usize];

        if after > most {
            pages.push(number);
            covered = covers;
            most = after.max(covers * TIMES_FINER_A_PAGE);
        }

        covers = after;
    }

    let gains_little = covers - covered < covered / LEAST_GAINED_BY_A_PAGE;

    if gains_little {
        pages.pop();
    }

    pages
}

fn rearranged(hierarchy: &Hierarchy, order: &[u32]) -> Hierarchy {
    let mut becomes = vec![0; order.len()];

    for (group, number) in order.iter().zip(0..) {
        becomes[*group as usize] = number;
    }

    let topmost = hierarchy.topmost as usize;
    let mut each: Vec<(Cluster, OneCluster<'_>)> = hierarchy
        .clusters
        .iter()
        .copied()
        .zip(hierarchy.each())
        .collect();

    let of_the_groups = each.split_off(topmost);
    let mut left = &of_the_groups[..];

    let of_each_group: Vec<&[_]> = hierarchy
        .groups
        .iter()
        .map(|group| {
            let (own, rest) = left.split_at(group.clusters as usize);

            left = rest;

            own
        })
        .collect();

    let mut laid = Hierarchy {
        topmost: hierarchy.topmost,
        groups: order
            .iter()
            .map(|group| hierarchy.groups[*group as usize])
            .collect(),
        ..Hierarchy::default()
    };

    let from_the_top = each.iter().chain(
        order
            .iter()
            .flat_map(|group| of_each_group[*group as usize]),
    );

    for (cluster, own) in from_the_top {
        laid.clusters.push(Cluster {
            made_by: cluster.made_by.map(|group| becomes[group as usize]),
            ..*cluster
        });
        laid.corners.extend_from_slice(own.corners);
        laid.triangles.extend_from_slice(own.triangles);
    }

    laid
}

pub fn laid_in_pages(hierarchy: &Hierarchy) -> (Hierarchy, Vec<u32>) {
    let mut order: Vec<u32> = (0..hierarchy.groups.len() as u32).collect();

    order.sort_by(|one, other| {
        let error = |group: &u32| hierarchy.groups[*group as usize].error;

        error(other).total_cmp(&error(one))
    });

    let pages = cut_into_pages(hierarchy, &order);
    let ends = pages.iter().copied().chain([order.len() as u32]);
    let mut first = 0;

    for end in ends {
        order[first..end as usize].sort_unstable();
        first = end as usize;
    }

    (rearranged(hierarchy, &order), pages)
}
