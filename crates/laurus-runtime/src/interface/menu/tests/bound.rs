use std::time::Duration;

use laurus_input::{Binding, Source};
use laurus_platform::{Button, Event, Key, PadButton, PadId, Position, Press, Scroll};

use super::{A_FRAME, Seen, opened, opened_again};
use crate::{
    interface::menu::{Does, LISTENS_FOR, Shows},
    settings::{CROUCH, Change, INVERT_STICK, Page, STICK_REST, STICK_SPEED},
    stage::Stage,
};

const MOST_STEPS: usize = 400;

#[derive(Clone, Copy, Debug)]
enum Hand {
    Keys,
    Pad,
    Pointer,
}

const fn clicks(button: Button, press: Press) -> Event {
    Event::PointerButton { button, press }
}

impl Hand {
    const ALL: [Self; 3] = [Self::Keys, Self::Pad, Self::Pointer];

    fn binds(self) -> Source {
        match self {
            Self::Keys => Source::Key(Key::KeyW),
            Self::Pad => Source::Pad(PadButton::East),
            Self::Pointer => Source::from(Button::Right),
        }
    }

    fn strikes(self, source: Source) -> Vec<Event> {
        [Press::Pressed, Press::Released]
            .into_iter()
            .map(|press| match source {
                Source::Key(key) => Event::Key { key, press },
                Source::Pad(button) => Event::PadButton {
                    pad: PadId(1),
                    button,
                    press,
                },
                other if other == Button::Left.into() => clicks(Button::Left, press),
                other if other == Button::Right.into() => clicks(Button::Right, press),
                other => panic!("{self:?} has no {other}"),
            })
            .collect()
    }

    fn goes_to(self, seen: &mut Seen, is_one: &dyn Fn(Does) -> bool) {
        let ways = match self {
            Self::Keys => [Key::ArrowDown, Key::ArrowRight, Key::ArrowLeft].map(Source::Key),
            Self::Pad => [PadButton::Down, PadButton::Right, PadButton::Left].map(Source::Pad),
            Self::Pointer => return points_at(seen, is_one),
        };

        for _ in 0..MOST_STEPS {
            if seen.over().is_some_and(is_one) {
                return;
            }

            let before = seen.interface().over();

            for way in ways {
                for event in self.strikes(way) {
                    assert!(seen.hears(&[event]));
                }

                if seen.interface().over() != before {
                    break;
                }
            }
        }

        panic!(
            "{self:?} never comes to what is asked for from {:?}",
            seen.over()
        );
    }

    fn chooses(self, seen: &mut Seen, is_one: impl Fn(Does) -> bool) {
        self.goes_to(seen, &is_one);

        let chooses = match self {
            Self::Keys => Source::Key(Key::Enter),
            Self::Pad => Source::Pad(PadButton::South),
            Self::Pointer => Source::from(Button::Left),
        };

        for event in self.strikes(chooses) {
            seen.hears(&[event]);
        }
    }

    fn opens(self, seen: &mut Seen, wanted: &Binding) {
        let index = seen
            .stage
            .bindings()
            .iter()
            .position(|binding| binding.is_of_the_same(wanted))
            .expect("it is bound");

        self.chooses(seen, |does| matches!(does, Does::Open(row) if row == index));

        assert!(matches!(seen.menu.shows, Shows::Sources(_)));
    }

    fn binds_too(self, seen: &mut Seen, wanted: &Binding) {
        self.opens(seen, wanted);
        self.chooses(
            seen,
            |does| matches!(does, Does::Listen(slot) if slot == wanted.sources.len()),
        );

        assert!(seen.menu.capture.is_some(), "{self:?} {}", wanted.label());

        for event in self.strikes(self.binds()) {
            seen.hears(&[event]);
        }

        seen.hears(&[]);
    }
}

fn points_at(seen: &mut Seen, is_one: &dyn Fn(Does) -> bool) {
    let button = seen
        .menu
        .layout
        .does
        .iter()
        .find(|(_, does)| is_one(**does))
        .map(|(button, _)| *button)
        .expect("a button there is");

    for _ in 0..MOST_STEPS {
        let laid = |of| seen.interface().is_laid_in(of).expect("it is laid out");
        let [across, down] = laid(button).middle();
        let [middle_of_the_list, _] = laid(seen.menu.list).middle();

        let points = |x: f32, y: f32| Event::PointerMoved {
            to: Position {
                x: f64::from(x),
                y: f64::from(y),
            },
        };
        let over_the_list = points(middle_of_the_list, laid(seen.menu.list).middle()[1]);
        let turns = Event::Scrolled(Scroll {
            notches_down: (f64::from(down - laid(seen.menu.list).middle()[1]) / 180.0)
                .clamp(-3.0, 3.0),
            ..Scroll::default()
        });

        seen.hears(&[points(across, down)]);

        if seen.interface().over() == Some(button) {
            return;
        }

        seen.hears(&[over_the_list, turns]);
    }

    panic!("the pointer never comes to what is asked for");
}

#[test]
fn everything_that_is_bound_is_bound_anew_by_keys_alone_by_a_pad_alone_and_by_a_pointer_alone() {
    for hand in Hand::ALL {
        let Some((scratch, gpu, mut seen)) = opened(&format!("bound-{hand:?}")) else {
            return;
        };

        seen.shows(Page::Controls);

        let all = seen.stage.bindings();
        let lacking: Vec<_> = all
            .iter()
            .filter(|binding| !binding.sources.contains(&hand.binds()))
            .collect();

        assert!(lacking.len() > 40, "{}", lacking.len());

        for binding in &lacking {
            hand.binds_too(&mut seen, binding);

            if matches!(seen.menu.shows, Shows::Clash(_)) {
                hand.chooses(&mut seen, |does| matches!(does, Does::KeepBoth));
            }

            hand.chooses(&mut seen, |does| matches!(does, Does::Back));

            assert!(matches!(seen.menu.shows, Shows::ThePage));
            assert!(matches!(
                seen.over(),
                Some(Does::Open(row)) if seen.menu.bindings[row].is_of_the_same(binding)
            ));
        }

        let again = opened_again(&scratch, &gpu);

        for bindings in [seen.stage.bindings(), again.bindings()] {
            assert_eq!(bindings.len(), all.len());

            for binding in bindings {
                assert!(
                    binding.sources.contains(&hand.binds()),
                    "{hand:?} {}",
                    binding.label()
                );
            }
        }
    }
}

fn of(seen: &Seen, context: &str, label: &str) -> Binding {
    seen.stage
        .bindings()
        .into_iter()
        .find(|binding| binding.context == context && binding.label() == label)
        .unwrap_or_else(|| panic!("{context} {label}"))
}

#[test]
fn a_clash_is_said_and_a_key_is_taken_from_what_had_it_or_shared_or_left() {
    let Some((_scratch, _gpu, mut seen)) = opened("clash") else {
        return;
    };
    let hand = Hand::Keys;
    let w = Source::Key(Key::KeyW);

    seen.shows(Page::Controls);

    let leap = of(&seen, "on-foot", "leap");

    hand.binds_too(&mut seen, &leap);

    assert!(seen.words().contains(&"Walk forward   ·   ON-FOOT".into()));
    assert!(!of(&seen, "on-foot", "leap").sources.contains(&w));

    seen.taps(&[Key::Escape]);

    assert!(matches!(seen.menu.shows, Shows::Sources(_)));
    assert!(!of(&seen, "on-foot", "leap").sources.contains(&w));

    hand.chooses(
        &mut seen,
        |does| matches!(does, Does::Listen(slot) if slot == leap.sources.len()),
    );
    seen.taps(&[Key::KeyW]);
    hand.chooses(&mut seen, |does| matches!(does, Does::UseItHereOnly));

    assert!(of(&seen, "on-foot", "leap").sources.contains(&w));
    assert!(!of(&seen, "on-foot", "walk forward").sources.contains(&w));
    assert!(of(&seen, "flying", "walk forward").sources.contains(&w));

    hand.chooses(&mut seen, |does| matches!(does, Does::PutBack));

    assert_eq!(of(&seen, "on-foot", "leap"), leap);
}

#[test]
fn listening_for_a_key_gives_up_by_itself_so_that_no_hand_is_caught_in_it() {
    let Some((_scratch, _gpu, mut seen)) = opened("gives-up") else {
        return;
    };

    seen.shows(Page::Controls);

    let leap = of(&seen, "on-foot", "leap");

    Hand::Pointer.opens(&mut seen, &leap);
    Hand::Pointer.chooses(&mut seen, |does| matches!(does, Does::Listen(0)));

    let says = |seen: &Seen, wanted: &str| seen.words().iter().any(|said| said.contains(wanted));

    assert!(says(&seen, "in 10 "), "{:?}", seen.words());

    let mut waited = Duration::ZERO;

    while seen.menu.capture.is_some() {
        seen.hears(&[]);
        waited += A_FRAME;

        if waited == A_FRAME * 100 {
            assert!(says(&seen, "in 9 "), "{:?}", seen.words());
        }
    }

    assert!(waited.abs_diff(LISTENS_FOR) <= A_FRAME * 2, "{waited:?}");
    assert_eq!(of(&seen, "on-foot", "leap"), leap);
    assert!(matches!(seen.menu.shows, Shows::Sources(_)));
}

#[test]
fn what_is_held_is_pressed_once_instead_where_a_person_says_and_that_is_kept_and_put_back() {
    let Some((scratch, gpu, mut seen)) = opened("once") else {
        return;
    };

    seen.shows(Page::Controls);

    let hurry = of(&seen, "on-foot", "hurry");
    let hand = Hand::Pad;

    let crouch = of(&seen, "on-foot", "crouch");

    hand.opens(&mut seen, &crouch);

    assert!(
        seen.menu
            .layout
            .does
            .values()
            .any(|does| matches!(does, Does::Alter(CROUCH)))
    );
    assert!(
        !seen
            .menu
            .layout
            .does
            .values()
            .any(|does| matches!(does, Does::PressOnce))
    );

    hand.chooses(&mut seen, |does| matches!(does, Does::Back));
    hand.opens(&mut seen, &hurry);
    hand.chooses(&mut seen, |does| matches!(does, Does::PressOnce));

    assert!(seen.words().contains(&"Press once".into()));
    assert!(of(&seen, "on-foot", "hurry").stays);

    let kept = opened_again(&scratch, &gpu);

    assert!(
        kept.bindings()
            .iter()
            .any(|one| one.is_of_the_same(&hurry) && one.stays)
    );

    hand.chooses(&mut seen, |does| matches!(does, Does::PutBack));

    assert_eq!(of(&seen, "on-foot", "hurry"), hurry);
}

#[test]
fn how_far_a_stick_is_heard_and_which_way_is_kept_and_restored_with_the_page() {
    let Some((scratch, gpu, mut seen)) = opened("stick") else {
        return;
    };
    let said = |stage: &Stage| [STICK_SPEED, INVERT_STICK, STICK_REST].map(|of| stage.setting(of));

    let as_made = said(&seen.stage);

    for (setting, to) in [(STICK_SPEED, 2.0), (INVERT_STICK, 1.0), (STICK_REST, 0.3)] {
        seen.stage.adjust(Change::Set(setting, to));
    }

    seen.stage.keep_what_is_preferred();

    assert_eq!(said(&seen.stage), [2.0, 1.0, 0.3]);
    assert_eq!(said(&opened_again(&scratch, &gpu)), [2.0, 1.0, 0.3]);

    seen.stage.adjust(Change::Reset(Page::Controls));

    assert_eq!(said(&seen.stage), as_made);
}

#[test]
fn a_key_held_with_another_is_picked_as_the_second_is_struck_and_kept() {
    let Some((scratch, gpu, mut seen)) = opened("two-together") else {
        return;
    };
    let key = |key, press| Event::Key { key, press };

    seen.shows(Page::Controls);

    let leap = of(&seen, "on-foot", "leap");
    let together = Source::named("ControlLeft+KeyW").expect("two together");

    Hand::Keys.opens(&mut seen, &leap);
    Hand::Keys.chooses(&mut seen, |does| matches!(does, Does::Listen(0)));

    seen.hears(&[key(Key::ControlLeft, Press::Pressed)]);

    assert!(
        seen.words()
            .iter()
            .any(|said| said.starts_with("Control Left   +")),
        "{:?}",
        seen.words()
    );

    seen.hears(&[key(Key::KeyW, Press::Pressed)]);

    assert!(seen.menu.capture.is_none());
    assert!(
        matches!(seen.menu.shows, Shows::Sources(_)),
        "a key alone is no clash with one held with another"
    );

    seen.hears(&[
        key(Key::KeyW, Press::Released),
        key(Key::ControlLeft, Press::Released),
    ]);

    assert_eq!(of(&seen, "on-foot", "leap").sources[0], together);
    assert!(seen.words().contains(&"Control Left + W".into()));

    let kept = opened_again(&scratch, &gpu);

    assert!(
        kept.bindings()
            .iter()
            .any(|one| one.is_of_the_same(&leap) && one.sources[0] == together)
    );
}

#[test]
fn the_wheel_and_what_goes_two_ways_are_said_by_what_they_do() {
    let Some((_scratch, _gpu, mut seen)) = opened("said-by-what-they-do") else {
        return;
    };

    seen.shows(Page::Controls);

    let words = seen.words();
    let says = |wanted: &str| words.iter().any(|said| said.contains(wanted));

    for wanted in ["Scroll up", "Fly faster", "Steer left", "Accelerate"] {
        assert!(says(wanted), "{wanted} is not among {words:?}");
    }

    assert!(!says("at nothing"));
}
