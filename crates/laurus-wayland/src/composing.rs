use std::mem;

use laurus_platform::{Event, Scale, Surrounding, Writing};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, protocol::wl_seat::WlSeat};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{self, ChangeCause, ContentHint, ContentPurpose, ZwpTextInputV3},
};

use crate::{seats::SeatName, state::State};

const WIDTH_OF_A_CARET: i32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    at: [i32; 2],
    high: i32,
    is_of_lines: bool,
    is_secret: bool,
    around: Option<Surrounding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tells {
    Nothing,
    ItEnds,
    ItBegins(Told),
    ItMoved { to: Told, text: Text },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Text {
    IsAsItWas,
    ChangedByTheInputMethod,
    ChangedOtherwise,
}

#[derive(Debug, Default)]
struct Composed {
    says: String,
    caret: Option<[usize; 2]>,
}

#[derive(Debug, Default)]
struct Coming {
    composed: Option<Composed>,
    taken_back: [u32; 2],
    written: String,
}

#[derive(Debug, Default)]
struct Conversation {
    is_entered: bool,
    told: Option<Told>,
    coming: Coming,
    is_composing: bool,
    has_just_written: bool,
}

#[derive(Default)]
pub struct Composing {
    input: Option<ZwpTextInputV3>,
    conversation: Conversation,
}

impl Told {
    fn of(writing: &Writing, scale: Scale) -> Self {
        let in_points = |pixels: f64| (pixels / scale.factor()).round() as i32;

        Self {
            at: [writing.caret.x, writing.caret.y].map(in_points),
            high: in_points(writing.high).max(1),
            is_of_lines: writing.is_of_lines,
            is_secret: writing.is_secret,
            around: writing
                .around
                .as_ref()
                .filter(|around| !writing.is_secret && !around.says().contains('\0'))
                .cloned(),
        }
    }
}

fn caret_in(begins: i32, ends: i32) -> Option<[usize; 2]> {
    let [begins, ends] = [begins, ends].map(|at| usize::try_from(at).ok());

    Some([begins?, ends?])
}

impl Conversation {
    fn tells(&mut self, wanted: Option<Told>) -> Tells {
        let has_just_written = mem::take(&mut self.has_just_written);

        if !self.is_entered || self.told == wanted {
            return Tells::Nothing;
        }

        let is_the_same_box = self
            .told
            .as_ref()
            .zip(wanted.as_ref())
            .is_some_and(|(before, now)| before.is_the_same_box_as(now));

        if is_the_same_box && self.is_composing {
            return Tells::Nothing;
        }

        let before = mem::replace(&mut self.told, wanted.clone());

        if let (true, Some(before), Some(now)) = (is_the_same_box, before, wanted.clone()) {
            let text = if before.around == now.around {
                Text::IsAsItWas
            } else if has_just_written {
                Text::ChangedByTheInputMethod
            } else {
                Text::ChangedOtherwise
            };

            return Tells::ItMoved { to: now, text };
        }

        self.is_composing = false;
        self.coming = Coming::default();

        wanted.map_or(Tells::ItEnds, Tells::ItBegins)
    }

    fn enters(&mut self) {
        self.is_entered = true;
        self.told = None;
    }

    fn leaves(&mut self, events: &mut Vec<Event>) {
        self.is_entered = false;
        self.told = None;
        self.coming = Coming::default();
        self.is_settled(events);
    }

    fn letters_in(&self, bytes: [u32; 2]) -> [usize; 2] {
        let [before, after] = bytes.map(|bytes| usize::try_from(bytes).unwrap_or(usize::MAX));

        self.told
            .as_ref()
            .and_then(|told| told.around.as_ref())
            .map_or([0; 2], |around| around.whole_letters_within(before, after))
    }

    fn is_settled(&mut self, events: &mut Vec<Event>) {
        let Coming {
            composed,
            taken_back,
            written,
        } = mem::take(&mut self.coming);

        let was_composing = mem::take(&mut self.is_composing);
        let has_written = !written.is_empty();
        let [before, after] = self.letters_in(taken_back);

        let has_taken_back = before > 0 || after > 0;

        self.has_just_written = was_composing || has_written || has_taken_back;

        if has_taken_back {
            events.push(Event::TakenBack { before, after });
        }

        if has_written {
            events.push(Event::Written { says: written });
        }

        match composed.filter(|composed| !composed.says.is_empty()) {
            Some(Composed { says, caret }) => {
                self.is_composing = true;
                events.push(Event::Composing { says, caret });
            }

            None if was_composing && !has_written => events.push(Event::Composing {
                says: String::new(),
                caret: None,
            }),

            None => {}
        }
    }
}

impl Composing {
    pub fn at(
        (name, seat): (SeatName, &WlSeat),
        manager: Option<&ZwpTextInputManagerV3>,
        queue: &QueueHandle<State>,
    ) -> Self {
        Self {
            input: manager.map(|manager| manager.get_text_input(seat, queue, name)),
            conversation: Conversation::default(),
        }
    }

    pub fn is_left(&mut self, events: &mut Vec<Event>) {
        self.conversation.leaves(events);
    }

    pub fn goes_back(&self) {
        if let Some(input) = &self.input {
            input.destroy();
        }
    }

    pub fn takes_text(&mut self, writing: Option<&Writing>, scale: Scale) {
        let Some(input) = &self.input else {
            return;
        };
        let wanted = writing.map(|writing| Told::of(writing, scale));

        match self.conversation.tells(wanted) {
            Tells::Nothing => return,
            Tells::ItEnds => input.disable(),

            Tells::ItMoved { to: told, text } => {
                told.places_the_caret(input);

                let cause = match text {
                    Text::IsAsItWas => None,
                    Text::ChangedByTheInputMethod => Some(ChangeCause::InputMethod),
                    Text::ChangedOtherwise => Some(ChangeCause::Other),
                };

                if let Some(cause) = cause {
                    told.says_what_is_around(input);
                    input.set_text_change_cause(cause);
                }
            }

            Tells::ItBegins(told) => {
                let (hint, purpose) = if told.is_secret {
                    (
                        ContentHint::HiddenText | ContentHint::SensitiveData,
                        ContentPurpose::Password,
                    )
                } else if told.is_of_lines {
                    (ContentHint::Multiline, ContentPurpose::Normal)
                } else {
                    (ContentHint::None, ContentPurpose::Normal)
                };

                input.enable();
                input.set_content_type(hint, purpose);
                told.places_the_caret(input);
                told.says_what_is_around(input);
            }
        }

        input.commit();
    }
}

impl Told {
    fn places_the_caret(&self, input: &ZwpTextInputV3) {
        let [x, y] = self.at;

        input.set_cursor_rectangle(x, y, WIDTH_OF_A_CARET, self.high);
    }

    fn says_what_is_around(&self, input: &ZwpTextInputV3) {
        let Some(around) = &self.around else {
            return;
        };
        let [caret, from] =
            [around.caret(), around.chosen_from()].map(|at| i32::try_from(at).unwrap_or(i32::MAX));

        input.set_surrounding_text(around.says().to_owned(), caret, from);
    }

    const fn is_the_same_box_as(&self, other: &Self) -> bool {
        self.is_secret == other.is_secret
            && self.is_of_lines == other.is_of_lines
            && self.around.is_some() == other.around.is_some()
    }
}

impl Dispatch<ZwpTextInputV3, SeatName> for State {
    fn event(
        state: &mut Self,
        _: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        name: &SeatName,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(seated) = state.seats.known(*name) else {
            return;
        };
        let conversation = &mut seated.composing.conversation;

        match event {
            zwp_text_input_v3::Event::Enter { .. } => conversation.enters(),
            zwp_text_input_v3::Event::Leave { .. } => conversation.leaves(&mut state.events),

            zwp_text_input_v3::Event::PreeditString {
                text,
                cursor_begin,
                cursor_end,
            } => {
                conversation.coming.composed = Some(Composed {
                    says: text.unwrap_or_default(),
                    caret: caret_in(cursor_begin, cursor_end),
                });
            }

            zwp_text_input_v3::Event::DeleteSurroundingText {
                before_length,
                after_length,
            } => conversation.coming.taken_back = [before_length, after_length],

            zwp_text_input_v3::Event::CommitString { text } => {
                conversation.coming.written = text.unwrap_or_default();
            }

            zwp_text_input_v3::Event::Done { .. } => conversation.is_settled(&mut state.events),
            _ => {}
        }
    }
}

delegate_noop!(State: ZwpTextInputManagerV3);

#[cfg(test)]
mod tests {
    use std::{num::NonZeroU32, slice};

    use laurus_platform::{Event, Position, Scale, Surrounding, Writing};

    use super::{Coming, Composed, Conversation, Tells, Text, Told, caret_in};

    fn told(x: i32, is_secret: bool) -> Told {
        Told {
            at: [x, 20],
            high: 30,
            is_of_lines: false,
            is_secret,
            around: None,
        }
    }

    fn beside(says: &str) -> Told {
        Told {
            around: Some(Surrounding::of(says, says.len(), says.len())),
            ..told(1, false)
        }
    }

    const fn moved(to: Told) -> Tells {
        Tells::ItMoved {
            to,
            text: Text::IsAsItWas,
        }
    }

    fn composed(says: &str) -> Coming {
        Coming {
            composed: Some(Composed {
                says: says.to_owned(),
                caret: Some([says.len(); 2]),
            }),
            ..Coming::default()
        }
    }

    fn heard(conversation: &mut Conversation, coming: Coming) -> Vec<Event> {
        let mut events = Vec::new();

        conversation.coming = coming;
        conversation.is_settled(&mut events);

        events
    }

    #[test]
    fn nothing_is_told_before_the_window_is_entered_and_everything_again_after_it_was_left() {
        let mut conversation = Conversation::default();
        let begins = Tells::ItBegins(told(1, false));

        assert_eq!(conversation.tells(Some(told(1, false))), Tells::Nothing);

        conversation.enters();

        assert_eq!(conversation.tells(None), Tells::Nothing);
        assert_eq!(conversation.tells(Some(told(1, false))), begins);
        assert_eq!(conversation.tells(Some(told(1, false))), Tells::Nothing);
        assert_eq!(
            conversation.tells(Some(told(2, false))),
            moved(told(2, false))
        );
        assert_eq!(
            conversation.tells(Some(told(2, true))),
            Tells::ItBegins(told(2, true))
        );
        assert_eq!(conversation.tells(None), Tells::ItEnds);

        conversation.tells(Some(told(1, false)));
        conversation.leaves(&mut Vec::new());
        conversation.enters();

        assert_eq!(conversation.tells(Some(told(1, false))), begins);
    }

    #[test]
    fn what_is_composed_is_said_as_it_changes_and_ends_with_what_was_written() {
        let mut conversation = Conversation::default();
        let nothing = Event::Composing {
            says: String::new(),
            caret: None,
        };

        assert_eq!(heard(&mut conversation, Coming::default()), []);
        assert_eq!(
            heard(&mut conversation, composed("に")),
            [Event::Composing {
                says: "に".to_owned(),
                caret: Some([3, 3]),
            }]
        );
        assert_eq!(
            heard(&mut conversation, composed("")),
            slice::from_ref(&nothing)
        );

        heard(&mut conversation, composed("にほん"));

        let written = Coming {
            written: "日本".to_owned(),
            ..Coming::default()
        };

        assert_eq!(
            heard(&mut conversation, written),
            [Event::Written {
                says: "日本".to_owned(),
            }]
        );

        heard(&mut conversation, composed("ご"));

        let mut events = Vec::new();

        conversation.leaves(&mut events);

        assert_eq!(events, [nothing]);
    }

    #[test]
    fn a_caret_that_moves_with_what_is_composed_is_told_once_that_is_written() {
        let mut conversation = Conversation::default();

        conversation.enters();
        conversation.tells(Some(told(1, false)));
        heard(&mut conversation, composed("に"));

        assert_eq!(conversation.tells(Some(told(9, false))), Tells::Nothing);

        heard(&mut conversation, composed(""));

        assert_eq!(
            conversation.tells(Some(told(9, false))),
            moved(told(9, false))
        );

        heard(&mut conversation, composed("に"));

        assert_eq!(conversation.tells(None), Tells::ItEnds);
    }

    #[test]
    fn letters_are_taken_back_by_the_text_that_was_told_and_before_anything_is_written() {
        let mut conversation = Conversation::default();
        let takes_back = |bytes| Coming {
            taken_back: bytes,
            written: "x".to_owned(),
            ..Coming::default()
        };
        let written = Event::Written {
            says: "x".to_owned(),
        };

        conversation.enters();

        assert_eq!(
            heard(&mut conversation, takes_back([3, 0])),
            slice::from_ref(&written)
        );

        conversation.tells(Some(beside("a日本")));

        for (bytes, before) in [([4, 9], 1), ([u32::MAX; 2], 3)] {
            assert_eq!(
                heard(&mut conversation, takes_back(bytes)),
                [Event::TakenBack { before, after: 0 }, written.clone()]
            );
        }
    }

    #[test]
    fn an_input_method_is_told_whether_it_changed_the_text_itself() {
        let mut conversation = Conversation::default();
        let changed = |says, text| Tells::ItMoved {
            to: beside(says),
            text,
        };

        conversation.enters();
        conversation.tells(Some(beside("a")));

        assert_eq!(
            conversation.tells(Some(beside("ab"))),
            changed("ab", Text::ChangedOtherwise)
        );

        heard(
            &mut conversation,
            Coming {
                written: "c".to_owned(),
                ..Coming::default()
            },
        );

        assert_eq!(
            conversation.tells(Some(beside("abc"))),
            changed("abc", Text::ChangedByTheInputMethod)
        );
        assert_eq!(
            conversation.tells(Some(beside("abcd"))),
            changed("abcd", Text::ChangedOtherwise)
        );
    }

    #[test]
    fn a_secret_and_a_text_the_protocol_cannot_carry_are_not_told() {
        let told = |says: &str, is_secret| {
            let writing = Writing {
                caret: Position::default(),
                high: 1.0,
                is_of_lines: false,
                is_secret,
                around: Some(Surrounding::of(says, 0, 0)),
            };

            Told::of(&writing, Scale::ONE).around.is_some()
        };

        assert!(told("a", false));
        assert!(!told("a", true));
        assert!(!told("a\0b", false));
    }

    #[test]
    fn a_caret_is_told_in_the_points_of_the_window_and_one_that_is_hidden_is_none() {
        let writing = Writing {
            caret: Position { x: 300.0, y: 30.0 },
            high: 45.0,
            is_of_lines: false,
            is_secret: false,
            around: None,
        };
        let scale = Scale::of_parts(NonZeroU32::new(180).expect("a scale"));

        assert_eq!(Told::of(&writing, scale), told(200, false));
        assert_eq!(caret_in(-1, -1), None);
        assert_eq!(caret_in(2, 4), Some([2, 4]));
    }
}
