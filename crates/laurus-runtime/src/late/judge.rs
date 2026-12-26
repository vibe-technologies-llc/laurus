use std::{
    collections::{BTreeMap, VecDeque},
    fmt,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread, Span};
use laurus_script::{
    Hook, ScriptTally, scripts_begin, scripts_each_frame, scripts_each_step, scripts_hear,
};

use crate::{
    cutscenes::scripts_hear_what_is_over, interface::the_interface_hears, minds::minds_are_heard,
    music::scripts_hear_the_beat, net::leading::scripts_lead_who_plays_here,
    players::players_come_and_go, speech::scripts_hear_the_language,
    sprites::scripts_hear_what_flipbooks_finished, stories::stories_are_heard,
    systems::system_name, verbs::scripts_feel_what_touches,
};

pub const MOST_LATE_KEPT: usize = 32;
const LATE_FROM_THIS_MANY_TIMES_ITS_USUAL: f64 = 1.5;
const LATE_FROM_THIS_FAR_OVER_ITS_USUAL: Duration = Duration::from_millis(4);
const A_CAUSE_EXPLAINS_THIS_MUCH: f64 = 0.3;
const A_PASS_IS_WHAT_A_WAIT_WAITS_FOR_FROM: f64 = 0.5;
const THE_USUAL_IS_OF: Duration = Duration::from_secs(2);
const A_NAME_FOLLOWS_WITHIN: f64 = 1.0;
const MOST_LENGTHS: usize = 512;
const FRAMES_TO_LEARN: u64 = 30;
const FORGOTTEN_BELOW: f64 = 10e-6;
const A_LINE_IS_LOGGED_EACH: Duration = Duration::from_secs(5);
const MOST_FRAMES_THE_CARD_IS_BEHIND: usize = 8;
const THREADS_OF_SYSTEMS: &str = "TaskPool (";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    pub is_paused: bool,
    pub is_in_a_menu: bool,
    pub is_stopped_in_a_script: bool,
    pub is_focused: bool,
    pub size: [u32; 2],
    pub scale: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Span,
    Pass,
    Wait,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blame {
    Over {
        sort: Sort,
        name: &'static str,
        by: Duration,
    },
    Script {
        name: &'static str,
        file: Arc<str>,
        hook: Hook,
        by: Duration,
    },
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Late {
    pub began: Instant,
    pub took: Duration,
    pub usual: Duration,
    pub scene: Arc<str>,
    pub blame: Blame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logged {
    pub late: Late,
    pub kept_back: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Heard<'a> {
    pub began: Instant,
    pub took: Duration,
    pub run: Option<u64>,
    pub threads: &'a [OfAThread],
    pub scripts: &'a ScriptTally,
}

type Times = BTreeMap<(Sort, &'static str), Duration>;

#[derive(Debug)]
struct Pending {
    began: Instant,
    took: Duration,
    run: Option<u64>,
    times: Times,
    scripts: ScriptTally,
    passes: Option<Times>,
}

#[derive(Debug, Default)]
pub struct Judge {
    watched: Option<(Arc<str>, Conditions)>,
    pending: VecDeque<Pending>,
    lengths: VecDeque<Duration>,
    lengths_sum: Duration,
    usual: BTreeMap<(Sort, &'static str), f64>,
    learnt: u64,
    learnt_passes: u64,
    kept: VecDeque<Late>,
    revision: u64,
    logged: Option<Instant>,
    kept_back: u32,
}

#[derive(Clone, Copy)]
struct Stretch {
    from: Duration,
    to: Duration,
}

fn milliseconds(of: Duration) -> f64 {
    of.as_secs_f64() * 1e3
}

pub(crate) fn script_systems() -> [(&'static str, &'static [Hook]); 14] {
    [
        (system_name(scripts_each_frame), &[Hook::EachFrame]),
        (system_name(scripts_each_step), &[Hook::EachStep]),
        (system_name(scripts_begin), &[Hook::Begins, Hook::ComesBack]),
        (system_name(scripts_hear), &[Hook::Told]),
        (system_name(scripts_lead_who_plays_here), &[Hook::Leads]),
        (
            system_name(scripts_feel_what_touches),
            &[Hook::Touches, Hook::LetsGo],
        ),
        (
            system_name(scripts_hear_what_flipbooks_finished),
            &[Hook::Finishes],
        ),
        (system_name(scripts_hear_the_language), &[Hook::Speaks]),
        (system_name(scripts_hear_what_is_over), &[Hook::Ends]),
        (system_name(scripts_hear_the_beat), &[Hook::Beats]),
        (
            system_name(players_come_and_go),
            &[Hook::Joins, Hook::Leaves],
        ),
        (system_name(minds_are_heard), &[Hook::TurnsTo]),
        (system_name(stories_are_heard), &[Hook::ComesTo]),
        (
            system_name(the_interface_hears),
            &[
                Hook::PicksUp,
                Hook::WouldTake,
                Hook::SetsDown,
                Hook::PutsBack,
                Hook::StandsOn,
            ],
        ),
    ]
}

fn hooks_of_a_system(name: &str) -> &'static [Hook] {
    static SYSTEMS: OnceLock<[(&'static str, &'static [Hook]); 14]> = OnceLock::new();

    SYSTEMS
        .get_or_init(script_systems)
        .iter()
        .find(|&&(system, _)| system == name)
        .map_or(&[], |&(_, hooks)| hooks)
}

impl fmt::Display for Late {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:.1} ms where {:.1} is usual, in {}: ",
            milliseconds(self.took),
            milliseconds(self.usual),
            self.scene
        )?;

        match &self.blame {
            Blame::Over {
                sort: Sort::Span,
                name,
                by,
            } => write!(formatter, "{name}, {:.1} ms over", milliseconds(*by)),

            Blame::Over {
                sort: Sort::Pass,
                name,
                by,
            } => write!(
                formatter,
                "{name} on the card, {:.1} ms over",
                milliseconds(*by)
            ),

            Blame::Over {
                sort: Sort::Wait,
                name,
                by,
            } => write!(
                formatter,
                "waiting ({name}), {:.1} ms over",
                milliseconds(*by)
            ),

            Blame::Script {
                name,
                file,
                hook,
                by,
            } => write!(
                formatter,
                "{name} ({file} {}), {:.1} ms over",
                hook.name(),
                milliseconds(*by)
            ),

            Blame::Nothing => formatter.write_str("nothing was over its usual"),
        }
    }
}

fn stretch_within(span: &Span, began: Instant, took: Duration) -> Stretch {
    let from = span.began.saturating_duration_since(began).min(took);
    let to = span.ended().saturating_duration_since(began).min(took);

    Stretch { from, to }
}

fn merged(mut stretches: Vec<Stretch>) -> Vec<Stretch> {
    stretches.sort_by_key(|stretch| stretch.from);

    let mut whole: Vec<Stretch> = Vec::with_capacity(stretches.len());

    for stretch in stretches {
        match whole.last_mut() {
            Some(last) if stretch.from <= last.to => last.to = last.to.max(stretch.to),
            _ => whole.push(stretch),
        }
    }

    whole
}

fn is_of_the_frames_work(thread: &OfAThread) -> bool {
    thread.took_them
        || thread
            .named
            .as_ref()
            .is_some_and(|named| named.starts_with(THREADS_OF_SYSTEMS))
}

fn adds_those_of(times: &mut Times, thread: &OfAThread, others: &[Stretch], heard: Heard<'_>) {
    let mut spans: Vec<(Stretch, &Span)> = thread
        .spans
        .iter()
        .map(|span| (stretch_within(span, heard.began, heard.took), span))
        .collect();

    spans.sort_by_key(|(stretch, span)| (stretch.from, span.depth));

    for (at, (stretch, span)) in spans.iter().enumerate() {
        let is_waiting = span.doing == Doing::Waiting;

        if is_waiting && !thread.took_them && span.depth == 0 {
            continue;
        }

        let inside = spans[at + 1..]
            .iter()
            .take_while(|(later, _)| later.from < stretch.to)
            .filter(|(_, later)| later.depth > span.depth)
            .map(|(later, _)| *later);
        let first = others.partition_point(|other| other.to <= stretch.from);
        let beside = others[first..]
            .iter()
            .take_while(|other| other.from < stretch.to)
            .copied();

        let covered: Duration = merged(inside.chain(beside).collect())
            .iter()
            .map(|held| {
                held.to
                    .min(stretch.to)
                    .saturating_sub(held.from.max(stretch.from))
            })
            .sum();
        let sort = if is_waiting { Sort::Wait } else { Sort::Span };

        *times.entry((sort, span.name)).or_default() +=
            (stretch.to - stretch.from).saturating_sub(covered);
    }
}

fn times_of(heard: Heard<'_>) -> Times {
    let of_the_work = heard
        .threads
        .iter()
        .filter(|thread| is_of_the_frames_work(thread));
    let on_other_threads = merged(
        of_the_work
            .clone()
            .filter(|thread| !thread.took_them)
            .flat_map(|thread| &thread.spans)
            .filter(|span| span.doing == Doing::Working)
            .map(|span| stretch_within(span, heard.began, heard.took))
            .collect(),
    );

    let mut times = Times::new();

    for thread in of_the_work {
        let others: &[Stretch] = if thread.took_them {
            &on_other_threads
        } else {
            &[]
        };

        adds_those_of(&mut times, thread, others, heard);
    }

    times
}

impl Judge {
    pub fn watches(&mut self, scene: &str, conditions: Conditions) {
        let is_as_before = self
            .watched
            .as_ref()
            .is_some_and(|(before, under)| &**before == scene && *under == conditions);

        if !is_as_before {
            self.starts_over();
            self.watched = Some((Arc::from(scene), conditions));
        }
    }

    pub fn starts_over(&mut self) {
        self.watched = None;
        self.pending.clear();
        self.lengths.clear();
        self.lengths_sum = Duration::ZERO;
        self.usual.clear();
        self.learnt = 0;
        self.learnt_passes = 0;
    }

    pub fn kept(&self) -> impl DoubleEndedIterator<Item = &Late> + ExactSizeIterator {
        self.kept.iter()
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn hears(
        &mut self,
        heard: Heard<'_>,
        card: Option<(u64, &[(&'static str, Duration)])>,
    ) -> Vec<Logged> {
        if self.watched.is_none() {
            return Vec::new();
        }

        self.pending.push_back(Pending {
            began: heard.began,
            took: heard.took,
            run: heard.run,
            times: times_of(heard),
            scripts: heard.scripts.clone(),
            passes: None,
        });

        if let Some((run, passes)) = card.filter(|(_, passes)| !passes.is_empty())
            && let Some(asked) = self
                .pending
                .iter_mut()
                .find(|pending| pending.run == Some(run) && pending.passes.is_none())
        {
            let mut times = Times::new();

            for &(name, took) in passes {
                *times.entry((Sort::Pass, name)).or_default() += took;
            }

            asked.passes = Some(times);
        }

        let mut logged = Vec::new();

        while self.pending.front().is_some_and(|first| {
            first.run.is_none()
                || first.passes.is_some()
                || self.pending.len() > MOST_FRAMES_THE_CARD_IS_BEHIND
        }) {
            if let Some(first) = self.pending.pop_front() {
                logged.extend(self.judges(first));
            }
        }

        logged
    }

    fn usual_length(&self) -> Duration {
        let mut lengths: Vec<Duration> = self.lengths.iter().copied().collect();

        if lengths.is_empty() {
            return Duration::ZERO;
        }

        let middle = lengths.len() / 2;

        *lengths.select_nth_unstable(middle).1
    }

    fn over_its_usual(&self, key: (Sort, &'static str), took: Duration) -> f64 {
        took.as_secs_f64() - self.usual.get(&key).copied().unwrap_or(0.0)
    }

    fn blamed(&self, frame: &Pending, extra: Duration) -> Blame {
        let most = |sort: Option<Sort>| {
            frame
                .times
                .iter()
                .chain(frame.passes.iter().flatten())
                .filter(|((found, _), _)| sort.is_none_or(|sort| *found == sort))
                .map(|(&key, &took)| (self.over_its_usual(key, took), key))
                .filter(|(over, _)| *over > 0.0)
                .max_by(|(one, first), (other, second)| {
                    one.total_cmp(other).then_with(|| second.cmp(first))
                })
        };

        let furthest = match most(None) {
            Some((over, (Sort::Wait, name))) => most(Some(Sort::Pass))
                .filter(|(pass, _)| *pass >= over * A_PASS_IS_WHAT_A_WAIT_WAITS_FOR_FROM)
                .or(Some((over, (Sort::Wait, name)))),
            found => found,
        };

        furthest
            .filter(|(over, _)| *over >= extra.as_secs_f64() * A_CAUSE_EXPLAINS_THIS_MUCH)
            .map_or(Blame::Nothing, |(over, (sort, name))| {
                let by = Duration::from_secs_f64(over);

                if sort == Sort::Span {
                    let hooks = hooks_of_a_system(name);

                    if !hooks.is_empty()
                        && let Some(worst) = frame.scripts.costliest_among(hooks)
                    {
                        return Blame::Script {
                            name,
                            file: Arc::clone(&worst.file),
                            hook: worst.hook,
                            by,
                        };
                    }
                }

                Blame::Over { sort, name, by }
            })
    }

    fn learns(&mut self, frame: &Pending, usual: Duration) {
        let lasted = if usual.is_zero() {
            frame.took
        } else {
            frame.took.min(usual)
        };
        let of_time = (lasted.as_secs_f64() / A_NAME_FOLLOWS_WITHIN).min(1.0);
        let share = |learnt: u64| of_time.max(1.0 / (learnt + 1) as f64);
        let (worked, passed) = (share(self.learnt), share(self.learnt_passes));

        for (&key, _) in frame.times.iter().chain(frame.passes.iter().flatten()) {
            self.usual.entry(key).or_insert(0.0);
        }

        self.usual.retain(|key, usual| {
            let (times, share) = match key.0 {
                Sort::Pass => match &frame.passes {
                    Some(passes) => (passes, passed),
                    None => return true,
                },
                Sort::Span | Sort::Wait => (&frame.times, worked),
            };
            let took = times.get(key).map_or(0.0, Duration::as_secs_f64);

            *usual += (took - *usual) * share;

            times.contains_key(key) || *usual >= FORGOTTEN_BELOW
        });

        self.learnt += 1;
        self.learnt_passes += u64::from(frame.passes.is_some());
        self.lengths.push_back(frame.took);
        self.lengths_sum += frame.took;

        while self.lengths.len() > 1
            && let Some(&oldest) = self.lengths.front()
            && (self.lengths.len() > MOST_LENGTHS || self.lengths_sum - oldest >= THE_USUAL_IS_OF)
        {
            self.lengths.pop_front();
            self.lengths_sum -= oldest;
        }
    }

    fn judges(&mut self, frame: Pending) -> Option<Logged> {
        let usual = self.usual_length();
        let is_late = self.learnt >= FRAMES_TO_LEARN
            && frame.took.as_secs_f64() > usual.as_secs_f64() * LATE_FROM_THIS_MANY_TIMES_ITS_USUAL
            && frame.took.saturating_sub(usual) > LATE_FROM_THIS_FAR_OVER_ITS_USUAL;

        let late = self
            .watched
            .as_ref()
            .filter(|_| is_late)
            .map(|(scene, _)| Late {
                began: frame.began,
                took: frame.took,
                usual,
                scene: Arc::clone(scene),
                blame: self.blamed(&frame, frame.took - usual),
            });

        self.learns(&frame, usual);

        late.and_then(|late| self.keeps(late))
    }

    fn keeps(&mut self, late: Late) -> Option<Logged> {
        self.kept.push_back(late.clone());
        self.revision += 1;

        if self.kept.len() > MOST_LATE_KEPT {
            self.kept.pop_front();
        }

        let is_too_soon = self.logged.is_some_and(|logged| {
            late.began.saturating_duration_since(logged) < A_LINE_IS_LOGGED_EACH
        });

        if is_too_soon {
            self.kept_back = self.kept_back.saturating_add(1);

            return None;
        }

        self.logged = Some(late.began);

        Some(Logged {
            late,
            kept_back: std::mem::take(&mut self.kept_back),
        })
    }
}

#[cfg(test)]
mod tests;
