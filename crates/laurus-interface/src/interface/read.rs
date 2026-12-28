use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{entity::Entity, world::World};
use laurus_core::{Asks, Is, Read, ReadId, Reading, Slid, Typed};

use super::{Does, Interface, Laid, Shown, Stroke, Typing};
use crate::{
    parts::{Slider, Words},
    speech::{Speech, given::Values},
};

const CAN_BE_CARRIED: &str = "engine.reading.can-be-carried";
const TAKES_IT: &str = "engine.reading.takes-it";
const DOES_NOT_TAKE_IT: &str = "engine.reading.does-not-take-it";
const BETWEEN_WORDS: &str = " ";

pub const fn read_as(of: Entity) -> ReadId {
    ReadId(of.to_bits())
}

struct Reads<'a> {
    laid: &'a Laid,
    opened: &'a [Entity],
    carried: Option<Entity>,
    is_taken: Option<(Entity, bool)>,
    seen: Vec<usize>,
    button_around: BTreeMap<usize, usize>,
    rows_begun: &'a BTreeMap<Entity, Vec<usize>>,
}

const fn is_one_to_choose(shown: &Shown, is_carrying: bool) -> bool {
    if is_carrying {
        shown.takes.is_some()
    } else {
        shown.button.is_some()
    }
}

impl Shown {
    fn says(&self) -> &str {
        match (&self.does, &self.words) {
            (Does::Type(_), _) | (_, None) => "",
            (_, Some(words)) => self.aloud.as_deref().unwrap_or(&words.says),
        }
    }

    fn is_called(&self) -> &str {
        &self.panel.called
    }
}

fn joined<'a>(said: impl Iterator<Item = &'a str>) -> String {
    let said: Vec<&str> = said
        .map(str::trim)
        .filter(|words| !words.is_empty())
        .collect();

    said.join(BETWEEN_WORDS)
}

impl<'a> Reads<'a> {
    fn of(interface: &'a Interface) -> Self {
        let laid = &interface.laid;
        let carried = interface.carries();
        let is_a_notice = |block: usize| {
            laid.shown[block].button.is_none()
                && laid
                    .itself_and_above(block)
                    .any(|above| laid.shown[above].panel.speaks_up)
        };

        let seen: Vec<usize> = laid
            .opened()
            .filter(|ordered| {
                laid.tops[ordered.top].opacity * laid.faded[ordered.block] > 0.0
                    && !laid.is_hidden(&laid.reached(ordered))
                    && !laid.is_in_a_hint(ordered.block)
                    && (laid.is_left_to_reach(ordered.block) || is_a_notice(ordered.block))
            })
            .map(|ordered| ordered.block)
            .collect();

        let button_around = seen
            .iter()
            .filter_map(|block| {
                let button = laid
                    .itself_and_above(*block)
                    .find(|above| is_one_to_choose(&laid.shown[*above], carried.is_some()))?;

                Some((*block, button))
            })
            .collect();

        Self {
            laid,
            opened: &interface.opened,
            carried,
            is_taken: interface
                .over
                .and_then(|over| Some((over, interface.is_taken_by(over)?))),
            seen,
            button_around,
            rows_begun: &interface.rows_begun,
        }
    }

    fn shown(&self, block: usize) -> &'a Shown {
        &self.laid.shown[block]
    }

    fn is_a_button(&self, block: usize) -> bool {
        is_one_to_choose(self.shown(block), self.carried.is_some())
    }

    fn opens(&self, block: usize) -> bool {
        self.laid.opens_once_chosen(self.shown(block).of)
    }

    fn takes_what_is_carried(&self, block: usize, world: &World) -> Option<bool> {
        let place = self.shown(block).of;
        let carried = self.carried?;

        self.shown(block).takes.as_ref()?;

        self.is_taken
            .filter(|(over, _)| *over == place)
            .map(|(_, takes)| takes)
            .or_else(|| (!Interface::takes_the_kind(world, carried, place)).then_some(false))
    }

    fn is_an_option(&self, block: usize) -> Is {
        let shown = self.shown(block);
        let is_chosen = shown.is_chosen;

        let opens_a_page = self.laid.offered.values().any(|offered| {
            offered
                .options
                .iter()
                .any(|offer| offer.block == block && offer.page.is_some())
        });

        if opens_a_page {
            Is::Tab { is_open: is_chosen }
        } else {
            Is::Option {
                is_chosen,
                is_in_a_list: self
                    .laid
                    .raised
                    .iter()
                    .any(|raised| self.laid.is_within(block, raised.block)),
            }
        }
    }

    fn describes(&self, block: usize, speech: Option<&Speech>, world: &World) -> String {
        let shown = self.shown(block);

        let of_hints = self
            .laid
            .hung
            .iter()
            .filter(|hung| {
                hung.from == block
                    && self.laid.shown[hung.block].panel.shown
                    && self.laid.shown[hung.block]
                        .aside
                        .as_ref()
                        .is_some_and(|aside| !aside.comes_once_chosen())
            })
            .flat_map(|hung| self.laid.all_in(hung.block))
            .map(|block| {
                let shown = self.shown(block);

                if shown.is_called().is_empty() {
                    shown.says()
                } else {
                    shown.is_called()
                }
            });
        let said = |key: &str| speech.and_then(|speech| speech.says(key, &Values::new()).says);

        let of_what_is_done = match self.takes_what_is_carried(block, world) {
            Some(true) => said(TAKES_IT),
            Some(false) => said(DOES_NOT_TAKE_IT),
            None if shown.drags.is_some() && self.carried.is_none() => said(CAN_BE_CARRIED),
            None => None,
        }
        .unwrap_or_default();

        joined(of_hints.chain([of_what_is_done.as_str()]))
    }

    fn within(&self, above: usize) -> impl Iterator<Item = usize> {
        self.seen
            .iter()
            .copied()
            .filter(move |block| self.laid.itself_and_above(*block).any(|one| one == above))
    }

    fn told_inside(&self, button: usize) -> impl Iterator<Item = &'a str> {
        self.seen
            .iter()
            .filter(move |block| self.button_around.get(block) == Some(&button))
            .map(move |block| {
                let shown = self.shown(*block);

                if *block == button || shown.is_called().is_empty() {
                    shown.says()
                } else {
                    shown.is_called()
                }
            })
    }

    fn told_beside(&self, button: usize) -> String {
        self.laid
            .itself_and_above(button)
            .skip(1)
            .take_while(|above| {
                self.within(*above)
                    .all(|block| block == button || !self.is_a_button(block))
            })
            .map(|above| {
                joined(
                    self.within(above)
                        .filter(|block| !self.button_around.contains_key(block))
                        .map(|block| self.shown(block).says()),
                )
            })
            .find(|words| !words.is_empty())
            .unwrap_or_default()
    }

    fn names_a_button(&self, block: usize) -> (String, String) {
        let shown = self.shown(block);
        let inside = joined(self.told_inside(block));

        if !shown.is_called().is_empty() {
            return (shown.is_called().to_owned(), inside);
        }

        if shown.is_a_choice {
            let beside = self.told_beside(block);

            return if beside.is_empty() {
                (inside, String::new())
            } else {
                (beside, inside)
            };
        }

        if !inside.is_empty() {
            return (inside, String::new());
        }

        let beside = self.told_beside(block);

        match &shown.does {
            Does::Type(written) if beside.is_empty() && written.is_a_hint => {
                (written.words.says.clone(), String::new())
            }

            _ => (beside, String::new()),
        }
    }

    fn is(&self, block: usize, typing: Option<&Typing>, world: &World) -> Option<Is> {
        let shown = self.shown(block);

        if self.laid.holder() == Some(block) && !self.is_a_button(block) {
            return Some(Is::Dialog);
        }

        if self.carried.is_some() && shown.takes.is_some() {
            return Some(Is::Place {
                takes: self.takes_what_is_carried(block, world),
            });
        }

        if self.is_a_button(block) {
            return Some(match &shown.does {
                _ if shown.option.is_some() => self.is_an_option(block),

                Does::Nothing | Does::Offers(_) if !self.opens(block) => Is::Button,

                Does::Nothing | Does::Offers(_) | Does::Opens(_) => Is::Opens {
                    is_open: self.opened.contains(&shown.of),
                },

                Does::Tick(tick) => Is::Tick {
                    is_ticked: tick.is_ticked,
                },
                Does::Slide(slider) => Is::Slider(slid(slider)),

                Does::Type(written) => {
                    let end = if written.is_a_hint {
                        0
                    } else {
                        written.words.says.len()
                    };
                    let chosen = typing
                        .filter(|typing| {
                            typing.of == shown.of && typing.composed.is_none() && !written.is_secret
                        })
                        .map(|typing| {
                            let says = world.get::<Words>(shown.of).map_or("", |words| &words.says);
                            let caret = typing.caret.held_in(says);

                            [caret.from, caret.at]
                        });

                    Is::Field(Typed {
                        hint: if written.is_a_hint {
                            written.words.says.clone()
                        } else {
                            String::new()
                        },
                        chosen: chosen.unwrap_or([end; 2]),
                        is_of_lines: written.is_of_lines(),
                        is_secret: written.is_secret,
                        rows_begin: self.rows_begun.get(&shown.of).cloned().unwrap_or_default(),
                    })
                }
            });
        }

        if self.button_around.contains_key(&block) {
            return None;
        }

        let is_called = !shown.is_called().is_empty();

        if !shown.says().trim().is_empty() {
            Some(Is::Words)
        } else if self.laid.scrolled.contains_key(&block) {
            Some(Is::List)
        } else if !is_called {
            None
        } else if shown.picture.is_some() {
            Some(Is::Picture)
        } else if let Some(bar) = &shown.bar {
            Some(Is::Filled {
                share: f64::from(bar.share),
            })
        } else {
            Some(Is::Group)
        }
    }

    fn names(&self, block: usize, is: &Is) -> (String, String) {
        let shown = self.shown(block);
        let [called, says] = [shown.is_called(), shown.says().trim()].map(str::to_owned);

        match (is, &shown.does) {
            (Is::Dialog, _) if called.is_empty() => {
                let asked = joined(
                    self.within(block)
                        .filter(|one| !self.button_around.contains_key(one))
                        .map(|one| self.shown(one).says()),
                );

                (asked, String::new())
            }

            (Is::Field(typed), Does::Type(written)) => {
                let (name, _) = self.names_a_button(block);
                let says = if typed.hint.is_empty() {
                    written.words.says.clone()
                } else {
                    String::new()
                };

                (name, says)
            }

            (
                Is::Button
                | Is::Tick { .. }
                | Is::Slider(_)
                | Is::Tab { .. }
                | Is::Option { .. }
                | Is::Opens { .. }
                | Is::Place { .. },
                _,
            ) => self.names_a_button(block),
            _ if called.is_empty() => (says, String::new()),
            _ => (called, says),
        }
    }
}

fn slid(slider: &Slider) -> Slid {
    Slid {
        at: f64::from(slider.at),
        least: f64::from(slider.least),
        most: f64::from(slider.most.max(slider.least)),
        step: f64::from(slider.a_step()),
    }
}

impl Interface {
    pub fn reads(&self, world: &World, title: String) -> Reading {
        let laid = &self.laid;
        let reads = Reads::of(self);
        let speech = world.get_resource::<Speech>();

        let told: BTreeMap<usize, Is> = reads
            .seen
            .iter()
            .filter_map(|block| Some((*block, reads.is(*block, self.typing.as_ref(), world)?)))
            .collect();
        let holds_others = |block: &usize| {
            matches!(told.get(block), Some(Is::Group | Is::Dialog | Is::List))
                || told.contains_key(block) && !reads.is_a_button(*block)
        };

        let mut held: BTreeMap<usize, Vec<ReadId>> = BTreeMap::new();
        let mut tops = Vec::new();

        for block in reads.seen.iter().filter(|block| told.contains_key(*block)) {
            let id = read_as(laid.shown[*block].of);

            match laid.itself_and_above(*block).skip(1).find(holds_others) {
                Some(above) => held.entry(above).or_default().push(id),
                None => tops.push(id),
            }
        }

        let parts: Vec<Read> = reads
            .seen
            .iter()
            .filter_map(|block| {
                let is = told.get(block)?.clone();
                let (name, says) = reads.names(*block, &is);
                let rect = laid.rects[*block];

                Some(Read {
                    id: read_as(laid.shown[*block].of),
                    is,
                    name,
                    says,
                    described: reads.describes(*block, speech, world),
                    at: rect.at,
                    size: rect.size,
                    holds: held.remove(block).unwrap_or_default(),
                    is_off: reads.is_a_button(*block)
                        && laid.shown[*block]
                            .button
                            .as_ref()
                            .is_some_and(|button| !button.is_on),
                    speaks_up: laid
                        .itself_and_above(*block)
                        .any(|above| laid.shown[above].panel.speaks_up),
                })
            })
            .collect();
        let known: BTreeSet<ReadId> = parts.iter().map(|part| part.id).collect();

        Reading {
            title,
            language: speech.map_or("", Speech::language).to_owned(),
            runs_left: speech.is_some_and(Speech::runs_left),
            size: laid.screen,
            parts,
            tops,
            stands_on: self
                .typed_in()
                .or(self.over)
                .map(read_as)
                .filter(|id| known.contains(id)),
        }
    }

    pub fn is_asked(&mut self, world: &mut World, of: Entity, asks: &Asks) -> Vec<Entity> {
        let is_there = self.buttons.iter().any(|button| button.of == of);

        if !is_there {
            return Vec::new();
        }

        let is_typed_in = self.typed_in() == Some(of);
        let mut chosen = Vec::new();

        self.over = Some(of);
        self.brings_what_is_over_into_sight(world);

        if !is_typed_in {
            chosen.extend(self.is_done_typing());
        }

        match asks {
            Asks::StandsOnIt => {}
            Asks::ChoosesIt => chosen.extend(self.chooses(world)),
            Asks::SetsItTo(to) => chosen.extend(slides(world, of, |slider| {
                let whole = slider.most - slider.least;

                if whole > 0.0 {
                    slider.at_a_share((*to as f32 - slider.least) / whole)
                } else {
                    slider.at
                }
            })),

            Asks::TakesAStep { is_more } => {
                let sign = if *is_more { 1.0 } else { -1.0 };

                chosen.extend(slides(world, of, |slider| slider.a_step_on(sign)));
            }

            Asks::Writes(says) => {
                if !is_typed_in {
                    self.chooses(world);
                }

                self.types(world, Stroke::ChoosesAll);
                self.types(world, Stroke::Writes(says.clone()));
            }
        }

        chosen
    }
}

fn slides(world: &mut World, of: Entity, to: impl Fn(&Slider) -> f32) -> Option<Entity> {
    let mut slider = world.get_mut::<Slider>(of)?;

    let to = to(&slider);

    if !to.is_finite() || slider.at == to {
        return None;
    }

    slider.at = to;

    Some(of)
}
