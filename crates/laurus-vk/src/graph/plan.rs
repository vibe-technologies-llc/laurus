use std::{collections::BTreeSet, fmt};

const PAST_THE_END: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    resource: usize,
    number: usize,
}

impl Version {
    pub const fn resource(self) -> usize {
        self.resource
    }

    pub const fn number(self) -> usize {
        self.number
    }

    pub const fn is_written(self) -> bool {
        self.number > 0
    }

    const fn replaced(self) -> Self {
        Self {
            resource: self.resource,
            number: self.number + 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misdeclared {
    NotOfThisGraph,
    ReadBeforeWritten,
    ReplacedTwice,
    ReadAndReplacedAtOnce,
    OnlyRead,
    KeptBeforeItWasReplaced,
}

impl fmt::Display for Misdeclared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotOfThisGraph => "names a resource of another graph",
            Self::ReadBeforeWritten => "reads what no pass has written",
            Self::ReplacedTwice => "replaces what another pass has already replaced",
            Self::ReadAndReplacedAtOnce => "reads the very thing it replaces",
            Self::OnlyRead => "writes what an earlier graph left to be read",
            Self::KeptBeforeItWasReplaced => "replaces what is kept for a later graph",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cycle {
    pub passes: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Made,
    Lent,
    LeftByAnEarlierGraph,
    Staying,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    ReadByNobody,
    ReadOnlyByDropped { passes: Vec<usize> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life {
    pub first: usize,
    pub last: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    pub makes: Version,
    pub is_built_upon: bool,
}

struct Resource<S> {
    shape: Option<S>,
    origin: Origin,
    written_by: Vec<Option<usize>>,
    is_kept: bool,
}

struct Replaced {
    version: Version,
    is_built_upon: bool,
}

#[derive(Default)]
struct Pass {
    reads: Vec<Version>,
    replaces: Vec<Replaced>,
    has_an_effect: bool,
}

impl Pass {
    fn touches(&self, resource: usize) -> bool {
        self.reads
            .iter()
            .chain(self.replaces.iter().map(|replaced| &replaced.version))
            .any(|version| version.resource == resource)
    }

    fn needs(&self) -> impl Iterator<Item = Version> {
        self.reads.iter().copied().chain(
            self.replaces
                .iter()
                .filter(|replaced| replaced.is_built_upon)
                .map(|replaced| replaced.version),
        )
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
    pub lives: Vec<Option<(usize, usize)>>,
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
    fn resource(&mut self, shape: Option<S>, origin: Origin) -> usize {
        self.resources.push(Resource {
            shape,
            origin,
            written_by: Vec::new(),
            is_kept: false,
        });

        self.resources.len() - 1
    }

    pub fn transient(&mut self, shape: S) -> Version {
        Version {
            resource: self.resource(Some(shape), Origin::Made),
            number: 0,
        }
    }

    pub fn lent(&mut self) -> Version {
        Version {
            resource: self.resource(None, Origin::Lent),
            number: 0,
        }
    }

    pub fn left_by_an_earlier_graph(&mut self) -> Version {
        self.already_written(Origin::LeftByAnEarlierGraph)
    }

    pub fn staying(&mut self) -> Version {
        self.already_written(Origin::Staying)
    }

    fn already_written(&mut self, origin: Origin) -> Version {
        let resource = self.resource(None, origin);

        self.resources[resource].written_by.push(None);

        Version {
            resource,
            number: 1,
        }
    }

    pub fn is_lent(&self, version: Version) -> bool {
        self.resources
            .get(version.resource)
            .is_some_and(|resource| resource.origin == Origin::Lent)
    }

    pub fn shape_of(&self, version: Version) -> Option<&S> {
        self.resources.get(version.resource)?.shape.as_ref()
    }

    pub fn latest_of(&self, resource: usize) -> Option<Version> {
        Some(Version {
            resource,
            number: self.resources.get(resource)?.written_by.len(),
        })
    }

    fn is_known(&self, version: Version) -> Result<(), Misdeclared> {
        match self.latest_of(version.resource) {
            Some(latest) if version.number <= latest.number => Ok(()),
            _ => Err(Misdeclared::NotOfThisGraph),
        }
    }

    pub fn pass(&mut self, has_an_effect: bool) -> usize {
        self.passes.push(Pass {
            has_an_effect,
            ..Pass::default()
        });

        self.passes.len() - 1
    }

    pub fn reads(&mut self, pass: usize, version: Version) -> Result<(), Misdeclared> {
        self.is_known(version)?;

        if !version.is_written() {
            return Err(Misdeclared::ReadBeforeWritten);
        }

        let Pass {
            reads, replaces, ..
        } = &mut self.passes[pass];

        if replaces
            .iter()
            .any(|replaced| replaced.version.resource == version.resource)
        {
            return Err(Misdeclared::ReadAndReplacedAtOnce);
        }

        reads.push(version);

        Ok(())
    }

    pub fn replaces(&mut self, pass: usize, version: Version) -> Result<Version, Misdeclared> {
        self.written(pass, version, false)
    }

    pub fn builds_upon(&mut self, pass: usize, version: Version) -> Result<Version, Misdeclared> {
        if self.is_known(version).is_ok() && !version.is_written() {
            return Err(Misdeclared::ReadBeforeWritten);
        }

        self.written(pass, version, true)
    }

    fn written(
        &mut self,
        pass: usize,
        version: Version,
        is_built_upon: bool,
    ) -> Result<Version, Misdeclared> {
        self.is_known(version)?;

        let resource = &mut self.resources[version.resource];

        if resource.origin == Origin::LeftByAnEarlierGraph {
            return Err(Misdeclared::OnlyRead);
        }

        if resource.is_kept {
            return Err(Misdeclared::KeptBeforeItWasReplaced);
        }

        if resource.written_by.len() != version.number {
            return Err(Misdeclared::ReplacedTwice);
        }

        if self.passes[pass]
            .reads
            .iter()
            .any(|read| read.resource == version.resource)
        {
            return Err(Misdeclared::ReadAndReplacedAtOnce);
        }

        if resource.written_by.last() == Some(&Some(pass)) {
            return Err(Misdeclared::ReplacedTwice);
        }

        resource.written_by.push(Some(pass));
        self.passes[pass].replaces.push(Replaced {
            version,
            is_built_upon,
        });

        Ok(version.replaced())
    }

    pub fn keeps(&mut self, version: Version) -> Result<(), Misdeclared> {
        self.is_known(version)?;

        if !version.is_written() {
            return Err(Misdeclared::ReadBeforeWritten);
        }

        if self.latest_of(version.resource) != Some(version) {
            return Err(Misdeclared::KeptBeforeItWasReplaced);
        }

        self.resources[version.resource].is_kept = true;

        Ok(())
    }

    fn writer_of(&self, version: Version) -> Option<usize> {
        let before = version.number.checked_sub(1)?;

        self.resources[version.resource]
            .written_by
            .get(before)
            .copied()
            .flatten()
    }

    pub fn resources(&self) -> impl Iterator<Item = (Origin, Option<&S>, bool)> {
        self.resources
            .iter()
            .map(|resource| (resource.origin, resource.shape.as_ref(), resource.is_kept))
    }

    pub fn read_by(&self, pass: usize) -> &[Version] {
        &self.passes[pass].reads
    }

    pub fn written_by(&self, pass: usize) -> impl Iterator<Item = Write> {
        self.passes[pass].replaces.iter().map(|replaced| Write {
            makes: replaced.version.replaced(),
            is_built_upon: replaced.is_built_upon,
        })
    }

    pub fn why_dropped(&self, pass: usize) -> Dropped {
        let made: Vec<Version> = self.written_by(pass).map(|write| write.makes).collect();
        let passes: Vec<usize> = (0..self.passes.len())
            .filter(|other| self.passes[*other].needs().any(|need| made.contains(&need)))
            .collect();

        if passes.is_empty() {
            Dropped::ReadByNobody
        } else {
            Dropped::ReadOnlyByDropped { passes }
        }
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
                    .filter(|resource| {
                        resource.is_kept
                            || matches!(resource.origin, Origin::Lent | Origin::Staying)
                    })
                    .filter_map(|resource| resource.written_by.last().copied().flatten()),
            )
            .collect();

        while let Some(index) = to_visit.pop() {
            if kept[index] {
                continue;
            }

            kept[index] = true;
            to_visit.extend(
                self.passes[index]
                    .needs()
                    .filter_map(|needed| self.writer_of(needed)),
            );
        }

        kept
    }

    fn uses_an_older_version(&self, pass: usize, than: Version) -> bool {
        let reads_one = self.passes[pass]
            .reads
            .iter()
            .any(|read| read.resource == than.resource && read.number < than.number);
        let wrote_one =
            self.resources[than.resource].written_by[..than.number - 1].contains(&Some(pass));

        reads_one || wrote_one
    }

    fn must_run_before(&self, kept: &[bool]) -> Vec<BTreeSet<usize>> {
        (0..self.passes.len())
            .map(|later| {
                if !kept[later] {
                    return BTreeSet::new();
                }

                let pass = &self.passes[later];
                let writers = pass.needs().filter_map(|needed| self.writer_of(needed));
                let users_of_what_is_replaced = pass.replaces.iter().flat_map(|replaced| {
                    let written = replaced.version.replaced();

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

                let last = if self.resources[resource].is_kept {
                    PAST_THE_END
                } else {
                    touched.next_back().unwrap_or(first)
                };

                Some((first, last))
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
            lives,
        })
    }
}

impl<S> Plan<S> {
    pub fn life_of(&self, resource: usize) -> Option<Life> {
        let (first, last) = (*self.lives.get(resource)?)?;

        Some(Life {
            first,
            last: (last != PAST_THE_END).then_some(last),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Cycle, Declared, Dropped, Life, Misdeclared, Version};

    const LARGE: u32 = 1080;
    const SMALL: u32 = 540;

    fn passed(
        declared: &mut Declared<u32>,
        reads: &[Version],
        replaces: &[Version],
        has_an_effect: bool,
    ) -> Result<Vec<Version>, Misdeclared> {
        let pass = declared.pass(has_an_effect);

        for read in reads {
            declared.reads(pass, *read)?;
        }

        replaces
            .iter()
            .map(|replaced| declared.replaces(pass, *replaced))
            .collect()
    }

    fn written(declared: &mut Declared<u32>, over: Version) -> Version {
        passed(declared, &[], &[over], false).expect("a pass")[0]
    }

    fn built_upon(declared: &mut Declared<u32>, over: Version) -> Version {
        let pass = declared.pass(false);

        declared.builds_upon(pass, over).expect("a pass")
    }

    fn observed(declared: &mut Declared<u32>, what: &[Version]) -> usize {
        passed(declared, what, &[], true).expect("a pass");

        declared.passes.len() - 1
    }

    fn derived(declared: &mut Declared<u32>, from: &[Version], shape: u32) -> Version {
        let fresh = declared.transient(shape);

        passed(declared, from, &[fresh], false).expect("a pass")[0]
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
    fn a_dropped_pass_is_told_apart_by_whether_anything_at_all_reads_it() {
        let mut declared = Declared::default();

        let first = declared.transient(LARGE);
        let first = written(&mut declared, first);
        let second = derived(&mut declared, &[first], LARGE);

        derived(&mut declared, &[second], LARGE);

        assert_eq!(
            [0, 1, 2].map(|pass| declared.why_dropped(pass)),
            [
                Dropped::ReadOnlyByDropped { passes: vec![1] },
                Dropped::ReadOnlyByDropped { passes: vec![2] },
                Dropped::ReadByNobody,
            ]
        );
    }

    #[test]
    fn a_life_runs_from_the_first_touch_to_the_last_and_past_the_end_where_it_is_kept() {
        let mut declared = Declared::default();

        let passing = declared.transient(LARGE);
        let history = declared.transient(LARGE);
        let passing = written(&mut declared, passing);

        let history = passed(&mut declared, &[passing], &[history], false).expect("a pass")[0];
        let unread = declared.transient(LARGE);

        written(&mut declared, unread);
        declared.keeps(history).expect("a picture to keep");
        observed(&mut declared, &[passing]);

        let plan = declared.plan().expect("a plan");

        assert_eq!(
            [0, 1, 2].map(|resource| plan.life_of(resource)),
            [
                Some(Life {
                    first: 0,
                    last: Some(2),
                }),
                Some(Life {
                    first: 1,
                    last: None,
                }),
                None,
            ]
        );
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
        let overwritten = passed(&mut declared, &[], &[screen], false).expect("a pass")[0];

        passed(&mut declared, &[scene], &[overwritten], false).expect("a pass");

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

        let one_replaced = passed(&mut declared, &[other], &[one], false).expect("a pass")[0];
        let other_replaced = passed(&mut declared, &[one], &[other], false).expect("a pass")[0];

        observed(&mut declared, &[one_replaced, other_replaced]);

        assert_eq!(
            declared.plan(),
            Err(Cycle {
                passes: vec![2, 3, 4]
            })
        );
    }

    #[test]
    fn what_cannot_be_is_refused_as_it_is_declared() {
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

        assert_eq!(
            passed(&mut declared, &[unwritten], &[], true),
            Err(Misdeclared::ReadBeforeWritten)
        );
        assert_eq!(
            passed(&mut declared, &[], &[old], false),
            Err(Misdeclared::ReplacedTwice)
        );
        assert_eq!(
            passed(&mut declared, &[old], &[new], false),
            Err(Misdeclared::ReadAndReplacedAtOnce)
        );
        assert_eq!(
            passed(&mut declared, &[foreign], &[], true),
            Err(Misdeclared::NotOfThisGraph)
        );
        assert_eq!(
            passed(&mut declared, &[newer_than_any], &[], true),
            Err(Misdeclared::NotOfThisGraph)
        );
        assert_eq!(declared.latest_of(new.resource()), Some(new));
        assert_eq!(
            passed(&mut declared, &[], &[new, new], false),
            Err(Misdeclared::ReplacedTwice)
        );
    }

    #[test]
    fn what_writes_upon_what_stays_is_run_though_nobody_reads_it_and_has_no_home() {
        let mut declared = Declared::<u32>::default();

        let staying = declared.staying();
        let pass = declared.pass(false);

        let upon = declared.builds_upon(pass, staying).expect("a version");

        assert!(upon.is_written());

        let plan = declared.plan().expect("a plan");

        assert_eq!((plan.order, plan.homes), (vec![0], vec![None]));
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

    #[test]
    fn building_upon_a_version_needs_the_pass_that_wrote_it() {
        let mut declared = Declared::default();

        let screen = declared.lent();
        let cleared = written(&mut declared, screen);
        let drawn = built_upon(&mut declared, cleared);

        built_upon(&mut declared, drawn);

        assert_eq!(declared.plan().expect("a plan").order, [0, 1, 2]);
    }

    #[test]
    fn what_was_never_written_cannot_be_built_upon() {
        let mut declared = Declared::default();

        let picture = declared.transient(LARGE);
        let pass = declared.pass(false);

        assert_eq!(
            declared.builds_upon(pass, picture),
            Err(Misdeclared::ReadBeforeWritten)
        );
    }

    #[test]
    fn what_is_kept_is_made_though_nothing_in_the_graph_reads_it() {
        let mut declared = Declared::default();

        let history = declared.transient(LARGE);
        let history = written(&mut declared, history);

        declared.keeps(history).expect("a picture to keep");

        let plan = declared.plan().expect("a plan");

        assert_eq!(plan.order, [0]);
        assert_eq!(plan.homes, [Some(0)]);
    }

    #[test]
    fn what_is_kept_shares_its_home_with_nothing_that_comes_after_it() {
        let mut declared = Declared::default();

        let history = declared.transient(LARGE);
        let history = written(&mut declared, history);
        let later = declared.transient(LARGE);

        declared.keeps(history).expect("a picture to keep");

        let later = written(&mut declared, later);

        observed(&mut declared, &[later]);

        assert_eq!(declared.plan().expect("a plan").homes, [Some(0), Some(1)]);
    }

    #[test]
    fn what_is_kept_is_the_last_there_is_of_it() {
        let mut declared = Declared::default();

        let picture = declared.transient(LARGE);
        let old = written(&mut declared, picture);
        let new = written(&mut declared, old);

        assert_eq!(
            declared.keeps(old),
            Err(Misdeclared::KeptBeforeItWasReplaced)
        );
        assert_eq!(declared.keeps(new), Ok(()));
        assert_eq!(
            passed(&mut declared, &[], &[new], false),
            Err(Misdeclared::KeptBeforeItWasReplaced)
        );
    }

    #[test]
    fn what_an_earlier_graph_left_is_read_and_never_written() {
        let mut declared = Declared::default();

        let left = declared.left_by_an_earlier_graph();

        observed(&mut declared, &[left]);

        let plan = declared.plan().expect("a plan");

        assert_eq!(plan.order, [0]);
        assert_eq!(plan.homes, [None]);
        assert_eq!(
            passed(&mut declared, &[], &[left], false),
            Err(Misdeclared::OnlyRead)
        );
    }
}
