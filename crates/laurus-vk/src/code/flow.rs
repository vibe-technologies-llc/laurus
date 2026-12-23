use std::collections::{BTreeMap, BTreeSet};

use super::{
    Refused, Result, Step,
    grammar::{Is, op, operand},
    kinds::Given,
};

const DEEPEST_BRANCHES: usize = 256;
const UNROLLED_OR_NOT: u32 = 3;

pub struct Block<'a> {
    pub steps: &'a [Step],
    pub goes_to: Vec<usize>,
}

enum Construct {
    Selection { merge: usize },
    Switch { merge: usize, cases: Vec<usize> },
    Loop { merge: usize, goes_on: usize },
    GoingOn { header: usize },
}

struct Walk<'a, 'b> {
    blocks: &'a [Block<'b>],
    numbered: &'a BTreeMap<u32, usize>,
    walked: BTreeSet<usize>,
    within: Vec<Construct>,
}

const fn ends_a_block(op: u32) -> bool {
    matches!(
        op,
        op::BRANCH | op::BRANCH_IF | op::SWITCH | op::RETURN | op::RETURN_VALUE | op::UNREACHABLE
    )
}

fn targets_of(step: &Step) -> Vec<u32> {
    match (step.op, step.operands.as_slice()) {
        (op::BRANCH, [to]) => vec![*to],
        (op::BRANCH_IF, [_, one, other, ..]) => vec![*one, *other],

        (op::SWITCH, [_, usual, cases @ ..]) => [*usual]
            .into_iter()
            .chain(cases.iter().skip(1).step_by(2).copied())
            .collect(),

        _ => Vec::new(),
    }
}

impl Walk<'_, '_> {
    fn numbered(&self, id: u32) -> Result<usize> {
        self.numbered
            .get(&id)
            .copied()
            .ok_or(Refused::BranchesAstray)
    }

    fn leaves(&self, to: usize) -> bool {
        for (above, construct) in self.within.iter().rev().enumerate() {
            match construct {
                Construct::Selection { merge } if *merge == to && above == 0 => return true,
                Construct::Selection { .. } => {}

                Construct::Switch { merge, cases } => {
                    if *merge == to || cases.contains(&to) && !self.walked.contains(&to) {
                        return true;
                    }
                }

                Construct::Loop { merge, goes_on } => return *merge == to || *goes_on == to,

                Construct::GoingOn { header } => {
                    return *header == to
                        || self.within.iter().rev().nth(above + 1).is_some_and(
                            |outer| matches!(outer, Construct::Loop { merge, .. } if *merge == to),
                        );
                }
            }
        }

        false
    }

    fn enters(&mut self, targets: &[usize]) -> Result<()> {
        let distinct: BTreeSet<usize> = targets.iter().copied().collect();

        for to in distinct {
            let is_a_case_of_its_own = matches!(
                self.within.last(),
                Some(Construct::Switch { merge, cases }) if *merge != to && cases.contains(&to)
            ) && !self.walked.contains(&to);

            if is_a_case_of_its_own || !self.leaves(to) {
                self.goes_through(to)?;
            }
        }

        Ok(())
    }

    fn goes_through(&mut self, from: usize) -> Result<()> {
        if self.within.len() > DEEPEST_BRANCHES {
            return Err(Refused::BranchesAstray);
        }

        let mut at = from;

        loop {
            if !self.walked.insert(at) {
                return Err(Refused::BranchesAstray);
            }

            let block = &self.blocks[at];
            let targets = block.goes_to.clone();
            let ends = &block.steps[block.steps.len() - 1];
            let merges = block.steps.len().checked_sub(2).map(|at| &block.steps[at]);

            match merges.map(|step| (step.op, step.operands.as_slice())) {
                Some((op::SELECTION_MERGE, [merge, ..])) => {
                    let merge = self.numbered(*merge)?;

                    self.within.push(if ends.op == op::SWITCH {
                        Construct::Switch {
                            merge,
                            cases: targets.clone(),
                        }
                    } else {
                        Construct::Selection { merge }
                    });
                    self.enters(&targets)?;
                    self.within.pop();
                    at = merge;
                }

                Some((op::LOOP_MERGE, [merge, goes_on, ..])) => {
                    let [merge, goes_on] = [self.numbered(*merge)?, self.numbered(*goes_on)?];

                    self.within.push(Construct::Loop { merge, goes_on });
                    self.enters(&targets)?;
                    self.within.push(Construct::GoingOn { header: at });
                    self.goes_through(goes_on)?;
                    self.within.pop();
                    self.within.pop();
                    at = merge;
                }

                _ => {
                    let onward: BTreeSet<usize> =
                        targets.into_iter().filter(|to| !self.leaves(*to)).collect();

                    match (onward.len(), onward.first()) {
                        (0, _) => return Ok(()),
                        (1, Some(next)) => at = *next,
                        _ => return Err(Refused::BranchesAstray),
                    }
                }
            }
        }
    }
}

pub fn blocks_of(steps: &[Step]) -> Result<(Vec<Block<'_>>, BTreeMap<u32, usize>)> {
    let first = steps
        .iter()
        .position(|step| step.op == op::LABEL)
        .ok_or(Refused::BranchesAstray)?;
    let is_led_by_its_parameters = steps[1..first].iter().all(|step| step.op == op::PARAMETER);
    let mut numbered = BTreeMap::new();
    let mut spans = Vec::new();
    let mut begun = None;

    for (at, step) in steps.iter().enumerate().skip(first) {
        match (begun, step.op) {
            (None, op::LABEL) => {
                begun = Some(at);

                if numbered.insert(step.operands[0], spans.len()).is_some() {
                    return Err(Refused::BranchesAstray);
                }
            }

            (Some(from), op) if ends_a_block(op) => {
                spans.push(&steps[from + 1..=at]);
                begun = None;
            }

            (Some(_), op::LABEL | op::PARAMETER | op::FUNCTION_END | op::FUNCTION) => {
                return Err(Refused::BranchesAstray);
            }

            (Some(from), op) => {
                let is_misplaced = match op {
                    op::PHI => steps[at - 1].op != op::PHI && at - 1 != from,

                    op::VARIABLE => {
                        !spans.is_empty() || steps[at - 1].op != op::VARIABLE && at - 1 != from
                    }

                    op::SELECTION_MERGE => steps
                        .get(at + 1)
                        .is_none_or(|next| !matches!(next.op, op::BRANCH_IF | op::SWITCH)),

                    op::LOOP_MERGE => {
                        let is_said_plainly =
                            matches!(step.operands.as_slice(), [_, _, ..=UNROLLED_OR_NOT]);

                        !is_said_plainly
                            || steps
                                .get(at + 1)
                                .is_none_or(|next| !matches!(next.op, op::BRANCH | op::BRANCH_IF))
                    }

                    _ => false,
                };

                if is_misplaced {
                    return Err(Refused::BranchesAstray);
                }
            }

            (None, op::FUNCTION_END) if at + 1 == steps.len() => {}
            (None, _) => return Err(Refused::BranchesAstray),
        }
    }

    if !is_led_by_its_parameters || begun.is_some() {
        return Err(Refused::BranchesAstray);
    }

    let blocks = spans
        .into_iter()
        .map(|steps| {
            let goes_to: Option<Vec<usize>> = targets_of(&steps[steps.len() - 1])
                .iter()
                .map(|id| numbered.get(id).copied().filter(|to| *to != 0))
                .collect();

            Ok(Block {
                steps,
                goes_to: goes_to.ok_or(Refused::BranchesAstray)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok((blocks, numbered))
}

pub fn come_from(blocks: &[Block<'_>]) -> Vec<BTreeSet<usize>> {
    let mut from = vec![BTreeSet::new(); blocks.len()];

    for (at, block) in blocks.iter().enumerate() {
        for to in &block.goes_to {
            from[*to].insert(at);
        }
    }

    from
}

fn in_the_order_they_are_left(blocks: &[Block<'_>]) -> Vec<usize> {
    let mut order = Vec::with_capacity(blocks.len());
    let mut met = vec![false; blocks.len()];
    let mut open = vec![(0_usize, 0_usize)];

    met[0] = true;

    while let Some((at, next)) = open.last_mut() {
        match blocks[*at].goes_to.get(*next) {
            Some(to) => {
                *next += 1;

                if !met[*to] {
                    met[*to] = true;
                    open.push((*to, 0));
                }
            }

            None => {
                order.push(*at);
                open.pop();
            }
        }
    }

    order
}

fn ruled_by(blocks: &[Block<'_>], from: &[BTreeSet<usize>]) -> Vec<Option<usize>> {
    let order = in_the_order_they_are_left(blocks);
    let mut place = vec![usize::MAX; blocks.len()];
    let mut rules: Vec<Option<usize>> = vec![None; blocks.len()];

    for (at, block) in order.iter().enumerate() {
        place[*block] = at;
    }

    rules[0] = Some(0);

    loop {
        let mut is_changed = false;

        for block in order.iter().rev().filter(|block| **block != 0) {
            let mut ruler: Option<usize> = None;

            for other in from[*block].iter().filter(|other| rules[**other].is_some()) {
                ruler = Some(match ruler {
                    None => *other,

                    Some(had) => {
                        let [mut one, mut two] = [had, *other];

                        while one != two {
                            while place[one] < place[two] {
                                one = rules[one].unwrap_or(0);
                            }

                            while place[two] < place[one] {
                                two = rules[two].unwrap_or(0);
                            }
                        }

                        one
                    }
                });
            }

            if rules[*block] != ruler {
                rules[*block] = ruler;
                is_changed = true;
            }
        }

        if !is_changed {
            return rules;
        }
    }
}

pub struct Rules(Vec<Option<usize>>);

struct Made<'a> {
    at: BTreeMap<u32, (usize, usize)>,
    rules: &'a Rules,
    given: &'a Given,
}

impl Rules {
    pub fn of(blocks: &[Block<'_>]) -> Self {
        Self(ruled_by(blocks, &come_from(blocks)))
    }

    fn is_reached(&self, block: usize) -> bool {
        self.0[block].is_some()
    }

    pub fn rules_over(&self, ruler: usize, block: usize) -> bool {
        let mut at = block;

        loop {
            if at == ruler {
                return true;
            }

            match self.0[at] {
                Some(above) if above != at => at = above,
                _ => return false,
            }
        }
    }
}

impl Made<'_> {
    fn is_there_at(&self, id: u32, (block, nth): (usize, usize)) -> bool {
        match self.at.get(&id) {
            Some((made_in, made_at)) if *made_in == block => *made_at < nth,
            Some((made_in, _)) => self.rules.rules_over(*made_in, block),
            None => !self.given.contains_key(&id),
        }
    }
}

fn everything_is_made_before_it_is_used(
    steps: &[Step],
    blocks: &[Block<'_>],
    numbered: &BTreeMap<u32, usize>,
    given: &Given,
) -> bool {
    let from = come_from(blocks);
    let rules = Rules(ruled_by(blocks, &from));
    let parameters: BTreeSet<u32> = steps
        .iter()
        .filter(|step| step.op == op::PARAMETER)
        .filter_map(Step::result)
        .collect();
    let made = Made {
        at: blocks
            .iter()
            .enumerate()
            .flat_map(|(block, held)| {
                held.steps
                    .iter()
                    .enumerate()
                    .filter_map(move |(nth, step)| Some((step.result()?, (block, nth))))
            })
            .collect(),
        rules: &rules,
        given,
    };

    let is_there =
        |id: u32, at: (usize, usize)| parameters.contains(&id) || made.is_there_at(id, at);

    blocks.iter().enumerate().all(|(block, held)| {
        held.steps.iter().enumerate().all(|(nth, step)| {
            if !rules.is_reached(block) {
                return true;
            }

            if step.op == op::PHI {
                let (pairs, _) = step.operands[2..].as_chunks::<2>();
                let come: BTreeSet<Option<usize>> = pairs
                    .iter()
                    .map(|[_, label]| numbered.get(label).copied())
                    .collect();

                return come.len() == pairs.len()
                    && come == from[block].iter().copied().map(Some).collect()
                    && pairs.iter().all(|[id, label]| {
                        numbered.get(label).is_some_and(|from| {
                            !rules.is_reached(*from) || is_there(*id, (*from, usize::MAX))
                        })
                    });
            }

            step.operands
                .iter()
                .enumerate()
                .filter(|(at, _)| operand(step.op, *at) == Is::Id)
                .filter(|(_, id)| !numbered.contains_key(id))
                .all(|(_, id)| is_there(*id, (block, nth)))
        })
    })
}

pub fn holds_together(steps: &[Step], given: &Given) -> Result<()> {
    let (blocks, numbered) = blocks_of(steps)?;

    let mut walk = Walk {
        blocks: &blocks,
        numbered: &numbered,
        walked: BTreeSet::new(),
        within: Vec::new(),
    };

    walk.goes_through(0)?;

    let is_walked_whole = walk.walked.len() == blocks.len();

    if !is_walked_whole || !everything_is_made_before_it_is_used(steps, &blocks, &numbered, given) {
        return Err(Refused::BranchesAstray);
    }

    Ok(())
}
