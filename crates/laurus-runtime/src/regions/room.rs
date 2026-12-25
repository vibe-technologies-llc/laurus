use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use laurus_scene::Id;

const WEIGHED_EVERY: Duration = Duration::from_millis(250);
const SHARE_LEFT_FOR_FINER_TEXTURES: u64 = 4;
const SHARE_TO_SPARE_FOR_ONE_THAT_COMES: u64 = 16;
const HOW_MUCH_NEARER_WHAT_IS_HERE_COUNTS: f64 = 0.9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Most {
    #[default]
    Any,
    Told(u64),
    OfTheDevice {
        most: u64,
        used: u64,
    },
}

#[derive(Clone, Copy)]
pub struct Room<'a> {
    pub most: Most,
    pub weighs: &'a dyn Fn(&str) -> u64,
}

pub struct Wanted<'a> {
    pub id: &'a Id,
    pub away: f64,
    pub is_here: bool,
    pub is_stood_in: bool,
    pub is_asked: bool,
    pub names: &'a BTreeSet<String>,
}

#[derive(Debug, Default)]
pub struct Weighed {
    since: Option<Duration>,
    files: BTreeMap<String, u64>,
    most: Option<u64>,
    shut_out: BTreeSet<Id>,
}

impl Room<'_> {
    pub const ANY: Room<'static> = Room {
        most: Most::Any,
        weighs: &|_| 0,
    };
}

impl Weighed {
    pub fn is_due(&mut self, passed: Duration) -> bool {
        let since = self.since.map(|since| since + passed);
        let is_due = since.is_none_or(|since| since >= WEIGHED_EVERY);

        self.since = Some(match since {
            Some(since) if !is_due => since,
            _ => Duration::ZERO,
        });

        is_due
    }

    pub fn weighs<'a>(&mut self, names: impl IntoIterator<Item = &'a String>, room: &Room<'_>) {
        let mut held = 0;
        let mut seen = BTreeSet::new();

        for name in names {
            if !seen.insert(name) {
                continue;
            }

            let bytes = (room.weighs)(name);

            held += bytes;

            if bytes > 0 {
                self.files.insert(name.clone(), bytes);
            }
        }

        self.most = match room.most {
            Most::Any => None,
            Most::Told(most) => Some(most),

            Most::OfTheDevice { most, used } => {
                let fills = most - most / SHARE_LEFT_FOR_FINER_TEXTURES;

                Some((held + fills).saturating_sub(used))
            }
        };
    }

    pub fn shuts_out(&mut self, mut wanted: Vec<Wanted<'_>>) {
        self.shut_out.clear();

        let Some(most) = self.most else {
            return;
        };

        let order = |wanted: &Wanted<'_>| {
            let nearer = if wanted.is_here {
                HOW_MUCH_NEARER_WHAT_IS_HERE_COUNTS
            } else {
                1.0
            };

            wanted.away * nearer
        };

        wanted.sort_by(|one, other| {
            other
                .is_stood_in
                .cmp(&one.is_stood_in)
                .then_with(|| other.is_asked.cmp(&one.is_asked))
                .then_with(|| order(one).total_cmp(&order(other)))
                .then_with(|| one.id.cmp(other.id))
        });

        let mut counted = BTreeSet::new();
        let mut held = 0;
        let mut is_full = false;

        for Wanted {
            id,
            is_here,
            is_stood_in,
            names,
            ..
        } in wanted
        {
            let adds: u64 = names
                .iter()
                .filter(|name| !counted.contains(*name))
                .filter_map(|name| self.files.get(name))
                .sum();
            let fits_within = if is_here {
                most
            } else {
                most - most / SHARE_TO_SPARE_FOR_ONE_THAT_COMES
            };

            let goes_with_what_it_is_in = id.around().any(|outer| self.shut_out.contains(&outer));
            let stays =
                is_stood_in || (!goes_with_what_it_is_in && !is_full && held + adds <= fits_within);

            if stays {
                held += adds;
                counted.extend(names);
            } else {
                is_full |= is_here;
                self.shut_out.insert(id.clone());
            }
        }
    }

    pub fn how_many_are_shut_out(&self) -> usize {
        self.shut_out.len()
    }

    pub fn shuts(&self, id: &Id) -> bool {
        self.shut_out.contains(id) || id.around().any(|outer| self.shut_out.contains(&outer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lies {
        id: Id,
        away: f64,
        is_here: bool,
        is_stood_in: bool,
        is_asked: bool,
        names: BTreeSet<String>,
    }

    fn lies(id: &str, away: f64, is_here: bool, names: &[&str]) -> Lies {
        Lies {
            id: Id::new(id).expect("an id"),
            away,
            is_here,
            is_stood_in: false,
            is_asked: false,
            names: names.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    fn shut_out(all: &[Lies], most: Most) -> Vec<String> {
        let mut weighed = Weighed::default();

        weighed.weighs(
            all.iter().flat_map(|lies| &lies.names),
            &Room {
                most,
                weighs: &|file| if file == "nothing" { 0 } else { 100 },
            },
        );
        weighed.shuts_out(
            all.iter()
                .map(|lies| Wanted {
                    id: &lies.id,
                    away: lies.away,
                    is_here: lies.is_here,
                    is_stood_in: lies.is_stood_in,
                    is_asked: lies.is_asked,
                    names: &lies.names,
                })
                .collect(),
        );

        weighed.shut_out.iter().map(Id::to_string).collect()
    }

    #[test]
    fn the_farthest_goes_first_and_what_two_share_is_counted_once() {
        let all = [
            lies("far", 90.0, true, &["c"]),
            lies("near", 10.0, true, &["a", "both"]),
            lies("middling", 50.0, true, &["both"]),
        ];

        assert!(shut_out(&all, Most::Any).is_empty());
        assert!(shut_out(&all, Most::Told(300)).is_empty());
        assert_eq!(shut_out(&all, Most::Told(299)), ["far"]);
        assert_eq!(shut_out(&all, Most::Told(199)), ["far", "middling", "near"]);
    }

    #[test]
    fn what_is_stood_in_never_goes_and_leaves_no_room_for_the_rest() {
        let mut all = [
            lies("here", 40.0, true, &["a", "b", "c"]),
            lies("near", 10.0, true, &["d"]),
        ];

        all[0].is_stood_in = true;

        for most in [Most::Told(0), Most::OfTheDevice { most: 8, used: 900 }] {
            assert_eq!(shut_out(&all, most), ["near"]);
        }
    }

    #[test]
    fn what_a_script_asked_for_has_its_room_before_what_nearness_brought_but_after_what_is_stood_in()
     {
        let mut all = [
            lies("stood", 30.0, true, &["a"]),
            lies("near", 10.0, true, &["b"]),
            lies("asked", 90.0, true, &["c"]),
        ];

        all[0].is_stood_in = true;
        all[2].is_asked = true;

        assert_eq!(shut_out(&all, Most::Told(200)), ["near"]);
        assert_eq!(shut_out(&all, Most::Told(100)), ["asked", "near"]);
    }

    #[test]
    fn one_that_is_here_does_not_give_way_to_one_that_is_as_near() {
        let all = [
            lies("comes", 50.0, false, &["a"]),
            lies("stands", 52.0, true, &["b"]),
        ];

        assert_eq!(shut_out(&all, Most::Told(150)), ["comes"]);
    }

    #[test]
    fn what_is_in_one_that_goes_goes_with_it() {
        let all = [
            lies("near", 5.0, true, &["a"]),
            lies("town", 50.0, true, &["b"]),
            lies("town/yard", 50.0, true, &["nothing"]),
        ];

        assert_eq!(shut_out(&all, Most::Told(100)), ["town", "town/yard"]);
    }

    #[test]
    fn what_is_full_is_the_device_but_what_is_left_for_finer_textures() {
        let all = [
            lies("near", 5.0, true, &["a"]),
            lies("far", 50.0, true, &["b"]),
        ];

        let fits = Most::OfTheDevice {
            most: 1000,
            used: 750,
        };
        let is_over = Most::OfTheDevice {
            most: 1000,
            used: 751,
        };

        assert!(shut_out(&all, fits).is_empty());
        assert_eq!(shut_out(&all, is_over), ["far"]);
    }
}
