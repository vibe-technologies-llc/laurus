use std::{collections::BTreeSet, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    resource: usize,
    number: usize,
}

impl Version {
    pub const fn resource(self) -> usize {
        self.resource
    }

    pub const fn is_written(self) -> bool {
        self.number > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misdeclared {
    NotOfThisGraph,
    ReadBeforeWritten,
    ReplacedTwice,
    ReadAndReplacedAtOnce,
}

impl fmt::Display for Misdeclared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotOfThisGraph => "names a resource of another graph",
            Self::ReadBeforeWritten => "reads what no pass has written",
            Self::ReplacedTwice => "replaces what another pass has already replaced",
            Self::ReadAndReplacedAtOnce => "reads the very thing it replaces",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cycle {
    pub passes: Vec<usize>,
}

struct Resource<S> {
    shape: Option<S>,
    written_by: Vec<usize>,
}

struct Pass {
    reads: Vec<Version>,
    replaces: Vec<Version>,
    has_an_effect: bool,
}

impl Pass {
    fn touches(&self, resource: usize) -> bool {
        self.reads
            .iter()
            .chain(&self.replaces)
            .any(|version| version.resource == resource)
    }
}

pub struct Declared<S> {
    resources: Vec<Resource<S>>,
    passes: Vec<Pass>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan<S> {
    pub order: Vec<usize>,
    pub homes: Vec<Option<usize>>,
    pub shapes: Vec<S>,
}

impl<S: Clone + PartialEq> Default for Declared<S> {
    fn default() -> Self {
        Self {
            resources: Vec::new(),
            passes: Vec::new(),
        }
    }
}

impl<S: Clone + PartialEq> Declared<S> {
    fn resource(&mut self, shape: Option<S>) -> Version {
        self.resources.push(Resource {
            shape,
            written_by: Vec::new(),
        });

        Version {
            resource: self.resources.len() - 1,
            number: 0,
        }
    }

    pub fn transient(&mut self, shape: S) -> Version {
        self.resource(Some(shape))
    }

    pub fn lent(&mut self) -> Version {
        self.resource(None)
    }

    pub fn is_lent(&self, version: Version) -> bool {
        self.resources
            .get(version.resource)
            .is_some_and(|resource| resource.shape.is_none())
    }

    pub fn latest_of(&self, resource: usize) -> Option<Version> {
        Some(Version {
            resource,
            number: self.resources.get(resource)?.written_by.len(),
        })
    }

    fn checked(&self, reads: &[Version], replaces: &[Version]) -> Result<(), Misdeclared> {
        for version in reads.iter().chain(replaces) {
            let latest = self
                .latest_of(version.resource)
                .ok_or(Misdeclared::NotOfThisGraph)?;

            if version.number > latest.number {
                return Err(Misdeclared::NotOfThisGraph);
            }
        }

        if reads.iter().any(|read| !read.is_written()) {
            return Err(Misdeclared::ReadBeforeWritten);
        }

        for (index, replaced) in replaces.iter().enumerate() {
            let again = replaces[..index]
                .iter()
                .any(|earlier| earlier.resource == replaced.resource);

            if again || self.latest_of(replaced.resource) != Some(*replaced) {
                return Err(Misdeclared::ReplacedTwice);
            }

            if reads.iter().any(|read| read.resource == replaced.resource) {
                return Err(Misdeclared::ReadAndReplacedAtOnce);
            }
        }

        Ok(())
    }

    pub fn pass(
        &mut self,
        reads: &[Version],
        replaces: &[Version],
        has_an_effect: bool,
    ) -> Result<Vec<Version>, Misdeclared> {
        self.checked(reads, replaces)?;

        let index = self.passes.len();
        let written = replaces
            .iter()
            .map(|replaced| {
                self.resources[replaced.resource].written_by.push(index);

                Version {
                    resource: replaced.resource,
                    number: replaced.number + 1,
                }
            })
            .collect();

        self.passes.push(Pass {
            reads: reads.to_vec(),
            replaces: replaces.to_vec(),
            has_an_effect,
        });

        Ok(written)
    }

    fn writer_of(&self, version: Version) -> Option<usize> {
        let before = version.number.checked_sub(1)?;

        self.resources[version.resource]
            .written_by
            .get(before)
            .copied()
    }

    fn kept(&self) -> Vec<bool> {
        let mut kept = vec![false; self.passes.len()];
        let mut to_visit: Vec<usize> = self
            .passes
            .iter()
            .enumerate()
            .filter(|(_, pass)| pass.has_an_effect)
            .map(|(index, _)| index)
            .chain(
                self.resources
                    .iter()
                    .filter(|resource| resource.shape.is_none())
                    .filter_map(|resource| resource.written_by.last().copied()),
            )
            .collect();

        while let Some(index) = to_visit.pop() {
            if kept[index] {
                continue;
            }

            kept[index] = true;
            to_visit.extend(
                self.passes[index]
                    .reads
                    .iter()
                    .filter_map(|read| self.writer_of(*read)),
            );
        }

        kept
    }

    fn uses_an_older_version(&self, pass: usize, than: Version) -> bool {
        let reads_one = self.passes[pass]
            .reads
            .iter()
            .any(|read| read.resource == than.resource && read.number < than.number);
        let wrote_one = self.resources[than.resource].written_by[..than.number - 1].contains(&pass);

        reads_one || wrote_one
    }

    fn must_run_before(&self, kept: &[bool]) -> Vec<BTreeSet<usize>> {
        (0..self.passes.len())
            .map(|later| {
                if !kept[later] {
                    return BTreeSet::new();
                }

                let pass = &self.passes[later];
                let writers = pass.reads.iter().filter_map(|read| self.writer_of(*read));
                let users_of_what_is_replaced = pass.replaces.iter().flat_map(|replaced| {
                    let written = Version {
                        resource: replaced.resource,
                        number: replaced.number + 1,
                    };

                    (0..self.passes.len())
                        .filter(move |earlier| self.uses_an_older_version(*earlier, written))
                });

                writers
                    .chain(users_of_what_is_replaced)
                    .filter(|earlier| kept[*earlier] && *earlier != later)
                    .collect()
            })
            .collect()
    }

    fn ordered(&self, kept: &[bool]) -> Result<Vec<usize>, Cycle> {
        let mut waits_for = self.must_run_before(kept);
        let mut left: BTreeSet<usize> = (0..self.passes.len()).filter(|pass| kept[*pass]).collect();

        let mut order = Vec::with_capacity(left.len());

        while let Some(next) = left
            .iter()
            .copied()
            .find(|pass| waits_for[*pass].is_empty())
        {
            left.remove(&next);
            order.push(next);

            for waiting in &mut waits_for {
                waiting.remove(&next);
            }
        }

        if left.is_empty() {
            Ok(order)
        } else {
            Err(Cycle {
                passes: left.into_iter().collect(),
            })
        }
    }

    fn lives(&self, order: &[usize]) -> Vec<Option<(usize, usize)>> {
        (0..self.resources.len())
            .map(|resource| {
                let mut touched = order
                    .iter()
                    .enumerate()
                    .filter(|(_, pass)| self.passes[**pass].touches(resource))
                    .map(|(position, _)| position);

                let first = touched.next()?;

                Some((first, touched.next_back().unwrap_or(first)))
            })
            .collect()
    }

    pub fn plan(&self) -> Result<Plan<S>, Cycle> {
        let order = self.ordered(&self.kept())?;
        let lives = self.lives(&order);

        let mut by_first_use: Vec<(usize, usize, usize, &S)> = lives
            .iter()
            .enumerate()
            .filter_map(|(resource, life)| {
                let (first, last) = (*life)?;

                Some((
                    first,
                    last,
                    resource,
                    self.resources[resource].shape.as_ref()?,
                ))
            })
            .collect();
        let mut homes = vec![None; self.resources.len()];
        let mut shapes: Vec<S> = Vec::new();
        let mut free_after: Vec<usize> = Vec::new();

        by_first_use.sort_by_key(|(first, _, resource, _)| (*first, *resource));

        for (first, last, resource, shape) in by_first_use {
            let reused =
                (0..shapes.len()).find(|home| shapes[*home] == *shape && free_after[*home] < first);
            let home = reused.unwrap_or(shapes.len());

            if reused.is_some() {
                free_after[home] = last;
            } else {
                shapes.push(shape.clone());
                free_after.push(last);
            }

            homes[resource] = Some(home);
        }

        Ok(Plan {
            order,
            homes,
            shapes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Cycle, Declared, Misdeclared, Version};

    const LARGE: u32 = 1080;
    const SMALL: u32 = 540;

    fn written(declared: &mut Declared<u32>, over: Version) -> Version {
        declared.pass(&[], &[over], false).expect("a pass")[0]
    }

    fn observed(declared: &mut Declared<u32>, what: &[Version]) -> usize {
        declared.pass(what, &[], true).expect("a pass");

        declared.passes.len() - 1
    }

    fn derived(declared: &mut Declared<u32>, from: &[Version], shape: u32) -> Version {
        let fresh = declared.transient(shape);

        declared.pass(from, &[fresh], false).expect("a pass")[0]
    }

    #[test]
    fn passes_run_in_the_order_they_are_declared_when_nothing_says_otherwise() {
        let mut declared = Declared::default();

        let first = declared.transient(LARGE);
        let first = written(&mut declared, first);
        let second = derived(&mut declared, &[first], LARGE);

        observed(&mut declared, &[second]);

        assert_eq!(declared.plan().expect("a plan").order, [0, 1, 2]);
    }

    #[test]
    fn a_pass_whose_work_reaches_nothing_kept_is_not_run() {
        let mut declared = Declared::default();

        let used = declared.transient(LARGE);
        let used = written(&mut declared, used);
        let unused = derived(&mut declared, &[used], LARGE);
        let unused_too = derived(&mut declared, &[unused], LARGE);

        observed(&mut declared, &[used]);

        let plan = declared.plan().expect("a plan");

        assert!(unused_too.is_written());
        assert_eq!(plan.order, [0, 3]);
        assert_eq!(plan.homes, [Some(0), None, None]);
        assert_eq!(plan.shapes, [LARGE]);
    }

    #[test]
    fn a_graph_with_nothing_to_keep_runs_nothing() {
        let mut declared = Declared::default();

        let picture = declared.transient(LARGE);

        written(&mut declared, picture);

        let plan = declared.plan().expect("a plan");

        assert!(plan.order.is_empty());
        assert!(plan.shapes.is_empty());
    }

    #[test]
    fn the_last_pass_to_write_what_was_lent_is_kept_with_all_it_needs() {
        let mut declared = Declared::default();

        let screen = declared.lent();
        let scene = declared.transient(LARGE);
        let scene = written(&mut declared, scene);
        let overwritten = declared.pass(&[], &[screen], false).expect("a pass")[0];

        declared
            .pass(&[scene], &[overwritten], false)
            .expect("a pass");

        let plan = declared.plan().expect("a plan");

        assert_eq!(plan.order, [0, 2]);
        assert_eq!(plan.homes, [None, Some(0)]);
    }

    #[test]
    fn a_reader_of_an_older_version_runs_before_the_pass_that_replaces_it() {
        let mut declared = Declared::default();

        let picture = declared.transient(LARGE);
        let old = written(&mut declared, picture);
        let new = written(&mut declared, old);

        let reads_new = observed(&mut declared, &[new]);
        let reads_old = observed(&mut declared, &[old]);

        assert_eq!(
            declared.plan().expect("a plan").order,
            [0, reads_old, 1, reads_new]
        );
    }

    #[test]
    fn a_reader_is_kept_ahead_of_a_replacement_even_past_a_version_nothing_reads() {
        let mut declared = Declared::default();

        let picture = declared.transient(LARGE);
        let first = written(&mut declared, picture);
        let never_read = written(&mut declared, first);
        let third = written(&mut declared, never_read);

        let reads_third = observed(&mut declared, &[third]);
        let reads_first = observed(&mut declared, &[first]);

        assert_eq!(
            declared.plan().expect("a plan").order,
            [0, reads_first, 2, reads_third]
        );
    }

    #[test]
    fn passes_that_each_need_what_the_other_replaces_are_a_cycle() {
        let mut declared = Declared::default();

        let one = declared.transient(LARGE);
        let other = declared.transient(LARGE);
        let one = written(&mut declared, one);
        let other = written(&mut declared, other);

        let one_replaced = declared.pass(&[other], &[one], false).expect("a pass")[0];
        let other_replaced = declared.pass(&[one], &[other], false).expect("a pass")[0];

        observed(&mut declared, &[one_replaced, other_replaced]);

        assert_eq!(
            declared.plan(),
            Err(Cycle {
                passes: vec![2, 3, 4]
            })
        );
    }

    #[test]
    fn what_cannot_be_is_refused_as_it_is_declared_and_declares_nothing() {
        let mut declared = Declared::default();
        let mut elsewhere = Declared::default();

        let picture = declared.transient(LARGE);
        let unwritten = declared.transient(LARGE);
        let old = written(&mut declared, picture);
        let new = written(&mut declared, old);
        let theirs = elsewhere.transient(LARGE);
        let theirs = written(&mut elsewhere, theirs);
        let theirs = written(&mut elsewhere, theirs);
        let newer_than_any = written(&mut elsewhere, theirs);
        let foreign = [elsewhere.transient(LARGE), elsewhere.transient(LARGE)][1];
        let passes = declared.passes.len();

        assert_eq!(
            declared.pass(&[unwritten], &[], true),
            Err(Misdeclared::ReadBeforeWritten)
        );
        assert_eq!(
            declared.pass(&[], &[old], false),
            Err(Misdeclared::ReplacedTwice)
        );
        assert_eq!(
            declared.pass(&[], &[new, new], false),
            Err(Misdeclared::ReplacedTwice)
        );
        assert_eq!(
            declared.pass(&[old], &[new], false),
            Err(Misdeclared::ReadAndReplacedAtOnce)
        );
        assert_eq!(
            declared.pass(&[foreign], &[], true),
            Err(Misdeclared::NotOfThisGraph)
        );
        assert_eq!(
            declared.pass(&[newer_than_any], &[], true),
            Err(Misdeclared::NotOfThisGraph)
        );
        assert_eq!(declared.passes.len(), passes);
        assert_eq!(declared.latest_of(new.resource()), Some(new));
    }

    #[test]
    fn two_things_of_one_shape_share_a_home_when_one_is_done_before_the_other_starts() {
        let mut declared = Declared::default();

        let first = declared.transient(LARGE);
        let first = written(&mut declared, first);

        observed(&mut declared, &[first]);

        let second = declared.transient(LARGE);
        let second = written(&mut declared, second);

        observed(&mut declared, &[second]);

        let plan = declared.plan().expect("a plan");

        assert_eq!(plan.homes, [Some(0), Some(0)]);
        assert_eq!(plan.shapes, [LARGE]);
    }

    #[test]
    fn two_things_in_use_at_once_never_share_a_home() {
        let mut declared = Declared::default();

        let first = declared.transient(LARGE);
        let first = written(&mut declared, first);
        let second = derived(&mut declared, &[first], LARGE);
        let third = derived(&mut declared, &[second], LARGE);

        observed(&mut declared, &[third]);

        let plan = declared.plan().expect("a plan");

        assert_eq!(plan.homes, [Some(0), Some(1), Some(0)]);
        assert_eq!(plan.shapes, [LARGE, LARGE]);
    }

    #[test]
    fn things_of_different_shapes_never_share_a_home() {
        let mut declared = Declared::default();

        let first = declared.transient(LARGE);
        let first = written(&mut declared, first);

        observed(&mut declared, &[first]);

        let second = declared.transient(SMALL);
        let second = written(&mut declared, second);

        observed(&mut declared, &[second]);

        let plan = declared.plan().expect("a plan");

        assert_eq!(plan.homes, [Some(0), Some(1)]);
        assert_eq!(plan.shapes, [LARGE, SMALL]);
    }

    #[test]
    fn however_a_chain_is_declared_no_two_things_alive_at_once_share_a_home() {
        for length in 1..12_usize {
            for reach in 1..4_usize {
                let mut declared = Declared::default();
                let mut made: Vec<Version> = Vec::new();

                for index in 0..length {
                    let from: Vec<Version> = made[index.saturating_sub(reach)..index].to_vec();

                    made.push(derived(&mut declared, &from, LARGE));
                }

                observed(&mut declared, &made[length - 1..]);

                let plan = declared.plan().expect("a plan");
                let lives = declared.lives(&plan.order);

                for one in 0..length {
                    for other in 0..one {
                        let (Some(a), Some(b)) = (lives[one], lives[other]) else {
                            continue;
                        };

                        let apart = a.1 < b.0 || b.1 < a.0;

                        assert!(
                            apart || plan.homes[one] != plan.homes[other],
                            "{length} {reach}: {one} and {other}"
                        );
                    }
                }

                assert!(plan.shapes.len() <= reach + 1, "{length} {reach}");
            }
        }
    }
}
