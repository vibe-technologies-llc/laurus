use std::mem;

use bevy_ecs::resource::Resource;
use laurus_interface::{Stroke, Taken, Toward, in_lines};
use laurus_platform::{Button, Event, Key, Modifiers, Press};

const MOST_STROKES_IN_A_FRAME: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Strokes {
    made: Vec<Stroke>,
    held: Modifiers,
    asks_to_paste: bool,
    asks_to_paste_the_selection: bool,
}

enum Heard {
    Made(Stroke),
    AskedToPaste,
    AskedToPasteTheSelection,
}

impl Strokes {
    pub fn made(&self) -> &[Stroke] {
        &self.made
    }

    pub(crate) fn has_something_asked(&self) -> bool {
        self.made.iter().any(|stroke| {
            matches!(
                stroke,
                Stroke::AsksOf { .. } | Stroke::PressesTwice { .. } | Stroke::PressesSecond { .. }
            )
        })
    }

    pub(crate) fn take_what_was_made(&mut self) -> Self {
        Self {
            made: mem::take(&mut self.made),
            ..Self::default()
        }
    }

    pub(crate) fn lets_go(&mut self) {
        *self = Self::default();
    }

    pub(crate) const fn takes_the_wish_to_paste(&mut self) -> bool {
        mem::replace(&mut self.asks_to_paste, false)
    }

    pub(crate) const fn takes_the_wish_to_paste_the_selection(&mut self) -> bool {
        mem::replace(&mut self.asks_to_paste_the_selection, false)
    }

    pub fn hears(&mut self, events: &[Event], spells: &dyn Fn(Key) -> Option<char>) {
        for event in events {
            let heard = match event {
                Event::Modified(held) => {
                    self.held = *held;

                    None
                }

                Event::Focused(false) => {
                    self.held = Modifiers::default();

                    None
                }

                Event::Typed { what } if !what.is_control() => {
                    Some(Heard::Made(Stroke::Letter(*what)))
                }

                Event::PointerButton {
                    button: Button::Middle,
                    press: Press::Pressed,
                } => Some(Heard::AskedToPasteTheSelection),

                Event::TakenBack { before, after } => Some(Heard::Made(Stroke::TakesBack {
                    before: *before,
                    after: *after,
                })),

                Event::Written { says } => Some(Heard::Made(Stroke::Writes(in_lines(says)))),

                Event::Composing { says, caret } => Some(Heard::Made(Stroke::Composes {
                    says: says.clone(),
                    caret: *caret,
                })),

                Event::Key {
                    key,
                    press: Press::Pressed,
                }
                | Event::KeyRepeated { key } => {
                    of_a_key(*key, self.held).or_else(|| of_a_letter(*key, self.held, spells))
                }

                _ => None,
            };

            match heard {
                Some(Heard::Made(stroke)) => self.makes(stroke),
                Some(Heard::AskedToPaste) => self.asks_to_paste = true,
                Some(Heard::AskedToPasteTheSelection) => self.asks_to_paste_the_selection = true,
                None => {}
            }
        }
    }

    pub(crate) fn pastes(&mut self, text: &str) {
        self.makes(Stroke::Writes(in_lines(text)));
    }

    pub(crate) fn pastes_at(&mut self, at: [f32; 2], text: &str) {
        self.makes(Stroke::PastesAt {
            at,
            says: in_lines(text),
        });
    }

    pub(crate) fn makes(&mut self, stroke: Stroke) {
        if self.made.len() < MOST_STROKES_IN_A_FRAME {
            self.made.push(stroke);
        }
    }
}

pub(super) fn stroke_of((key, held): (Key, Modifiers)) -> Option<Stroke> {
    match of_a_key(key, held).or_else(|| of_a_letter(key, held, &|_| None))? {
        Heard::Made(stroke) => Some(stroke),
        Heard::AskedToPaste | Heard::AskedToPasteTheSelection => None,
    }
}

fn of_a_key(key: Key, held: Modifiers) -> Option<Heard> {
    let by_words = held.control;
    let goes = |toward| Stroke::Goes {
        toward,
        chooses: held.shift,
    };

    let stroke = match key {
        Key::Backspace if by_words => Stroke::Takes(Taken::WordBack),
        Key::Backspace => Stroke::Takes(Taken::Back),
        Key::Delete if by_words => Stroke::Takes(Taken::WordAhead),
        Key::Delete if held.shift => Stroke::Cuts,
        Key::Delete => Stroke::Takes(Taken::Ahead),
        Key::Insert if by_words => Stroke::Copies,
        Key::Insert if held.shift => return Some(Heard::AskedToPaste),
        Key::ArrowLeft if by_words => goes(Toward::WordLeft),
        Key::ArrowLeft => goes(Toward::Left),
        Key::ArrowRight if by_words => goes(Toward::WordRight),
        Key::ArrowRight => goes(Toward::Right),
        Key::ArrowUp => goes(Toward::Up),
        Key::ArrowDown => goes(Toward::Down),
        Key::PageUp => goes(Toward::PageUp),
        Key::PageDown => goes(Toward::PageDown),
        Key::Home if by_words => goes(Toward::First),
        Key::Home => goes(Toward::Start),
        Key::End if by_words => goes(Toward::Last),
        Key::End => goes(Toward::End),
        Key::Enter | Key::NumpadEnter if by_words => Stroke::Done,
        Key::Enter | Key::NumpadEnter => Stroke::Breaks,
        Key::Escape => Stroke::GivesUp,
        _ => return None,
    };

    Some(Heard::Made(stroke))
}

fn of_a_letter(key: Key, held: Modifiers, spells: &dyn Fn(Key) -> Option<char>) -> Option<Heard> {
    if !held.control || held.alt || held.logo {
        return None;
    }

    let spelled = spells(key).filter(char::is_ascii_alphabetic);
    let letter = spelled.or(match key {
        Key::KeyA => Some('a'),
        Key::KeyC => Some('c'),
        Key::KeyV => Some('v'),
        Key::KeyX => Some('x'),
        _ => None,
    })?;

    Some(match letter.to_ascii_lowercase() {
        'a' => Heard::Made(Stroke::ChoosesAll),
        'c' => Heard::Made(Stroke::Copies),
        'v' => Heard::AskedToPaste,
        'x' => Heard::Made(Stroke::Cuts),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use laurus_interface::{Stroke, Taken, Toward};
    use laurus_platform::{Button, Event, Key, Modifiers, Press};

    use super::Strokes;

    const CONTROL: Modifiers = Modifiers {
        shift: false,
        control: true,
        alt: false,
        logo: false,
    };
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        control: false,
        ..CONTROL
    };

    fn pressed(key: Key) -> Event {
        Event::Key {
            key,
            press: Press::Pressed,
        }
    }

    #[test]
    fn what_is_held_says_what_a_key_does_to_a_text() {
        let mut strokes = Strokes::default();

        strokes.hears(
            &[
                Event::Modified(SHIFT),
                pressed(Key::ArrowLeft),
                pressed(Key::Delete),
                Event::Modified(CONTROL),
                pressed(Key::ArrowRight),
                pressed(Key::Backspace),
                Event::Modified(Modifiers::default()),
                pressed(Key::ArrowRight),
            ],
            &|_| None,
        );

        let goes = |toward, chooses| Stroke::Goes { toward, chooses };

        assert_eq!(
            strokes.made(),
            [
                goes(Toward::Left, true),
                Stroke::Cuts,
                goes(Toward::WordRight, false),
                Stroke::Takes(Taken::WordBack),
                goes(Toward::Right, false),
            ]
        );
    }

    #[test]
    fn a_shortcut_follows_the_letter_on_the_key_and_its_place_where_that_is_of_another_script() {
        let mut strokes = Strokes::default();
        let spells = |key| match key {
            Key::KeyQ => Some('a'),
            Key::KeyA => Some('q'),
            Key::KeyV => Some('м'),
            _ => None,
        };

        strokes.hears(
            &[
                Event::Modified(CONTROL),
                pressed(Key::KeyQ),
                pressed(Key::KeyA),
                pressed(Key::KeyV),
            ],
            &spells,
        );

        assert_eq!(strokes.made(), [Stroke::ChoosesAll]);
        assert!(strokes.takes_the_wish_to_paste());
        assert!(!strokes.takes_the_wish_to_paste());
    }

    #[test]
    fn a_middle_press_wishes_to_paste_the_selection_and_makes_no_stroke() {
        let mut strokes = Strokes::default();
        let middle = |button, press| Event::PointerButton { button, press };

        strokes.hears(
            &[
                middle(Button::Left, Press::Pressed),
                middle(Button::Middle, Press::Released),
            ],
            &|_| None,
        );

        assert!(!strokes.takes_the_wish_to_paste_the_selection());

        strokes.hears(&[middle(Button::Middle, Press::Pressed)], &|_| None);
        strokes.pastes_at([1.0, 2.0], "a\nb");

        assert!(strokes.takes_the_wish_to_paste_the_selection());
        assert!(!strokes.takes_the_wish_to_paste_the_selection());
        assert!(!strokes.takes_the_wish_to_paste());
        assert_eq!(
            strokes.made(),
            [Stroke::PastesAt {
                at: [1.0, 2.0],
                says: "a\nb".to_owned()
            }]
        );
    }
}
