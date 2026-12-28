use bevy_ecs::{entity::Entity, world::World};
use laurus_core::{Asks, Is, Reading, Typed};

use super::{SIZE, goes, said, typing_in, with_a_menu};
use crate::{
    interface::{Interface, Stroke, Taken, Toward, Way, read_as},
    parts::{Field, Panel, Words},
};

const OF_FOUR: usize = 4;
const LONG: &str =
    "The bridge is out, so walk along the river to the mill and ask for Marta there.";
const IN_ARABIC: &str =
    "الجسر مكسور فامش على طول النهر حتى الطاحونة واسأل هناك عن مارتا قبل المساء من فضلك";

fn of_lines() -> Field {
    Field {
        lines: OF_FOUR as i32,
        most: 2000,
        ..Field::default()
    }
}

fn written_in(says: &str, field: Field) -> (World, Interface, Entity) {
    let (mut world, mut interface, of) = typing_in(says, field);

    let mut panel = world.get_mut::<Panel>(of).expect("a panel");

    panel.wide = Some(400.0);
    panel.high = None;
    interface.lays_out(&mut world, SIZE, &|_| None);

    (world, interface, of)
}

fn caret(interface: &mut Interface) -> [f32; 2] {
    interface.writes_at().expect("a caret").caret.at
}

fn types(world: &mut World, interface: &mut Interface, stroke: Stroke) {
    interface.types(world, stroke);
    interface.lays_out(world, SIZE, &|_| None);
}

fn stands_at(world: &World, interface: &Interface) -> usize {
    interface.what_is_typed(world).expect("a text").1.at
}

#[test]
fn a_field_of_several_lines_is_as_high_as_they_are_and_breaks_what_is_too_wide() {
    let (_, one_line, _) = written_in(LONG, Field::default());
    let (world, mut several, of) = written_in(LONG, of_lines());

    let [low, high] = [&one_line, &several].map(|interface| interface.buttons[0].rect.size[1]);
    let page = several.page(&world, of).expect("a page");

    assert_eq!(page.rows_shown, OF_FOUR);
    assert!(page.places.at(LONG.len()).row >= 2);
    assert!(high > low * 1.5, "{low} {high}");
}

#[test]
fn a_line_is_broken_where_one_asks_and_the_field_is_done_with_where_one_says_so() {
    let (mut world, mut interface, of) = written_in("one", of_lines());

    let before = caret(&mut interface);

    types(&mut world, &mut interface, Stroke::Breaks);

    let after = caret(&mut interface);

    assert!(
        after[1] > before[1] && after[0] < before[0],
        "{before:?} {after:?}"
    );

    types(&mut world, &mut interface, Stroke::Letter('b'));
    types(
        &mut world,
        &mut interface,
        Stroke::Writes("c\r\nd\u{2028}e".into()),
    );

    assert_eq!(said(&world, of), "one\nbc\nd\ne");
    assert_eq!(interface.types(&mut world, Stroke::Done), Some(of));

    let (mut world, mut interface, of) = written_in("one", Field::default());

    types(&mut world, &mut interface, Stroke::Writes("b\nc".into()));

    assert_eq!(said(&world, of), "oneb c");
    assert_eq!(interface.types(&mut world, Stroke::Breaks), Some(of));
}

#[test]
fn a_caret_goes_by_lines_and_keeps_its_place_along_them_past_a_short_one() {
    let (mut world, mut interface, _) = written_in("a long line\nab\nanother line", of_lines());

    let mut after = |toward| {
        types(&mut world, &mut interface, goes(toward));

        stands_at(&world, &interface)
    };

    assert_eq!(after(Toward::First), 0);
    assert_eq!(after(Toward::End), 11);
    assert_eq!(after(Toward::Down), 14);

    let third = after(Toward::Down);

    assert!((22..=27).contains(&third), "{third}");
    assert_eq!(after(Toward::Up), 14);
    assert_eq!(after(Toward::Up), 11);
    assert_eq!(after(Toward::Start), 0);
    assert_eq!(after(Toward::Up), 0);
    assert_eq!(after(Toward::Down), 12);
    assert_eq!(after(Toward::Left), 11);
    assert_eq!(after(Toward::Right), 12);
    assert_eq!(after(Toward::Last), 27);
    assert_eq!(after(Toward::Down), 27);
}

#[test]
fn a_field_follows_its_caret_down_and_is_looked_through_by_a_wheel_until_something_is_typed() {
    let says = (0..40)
        .map(|line| format!("line {line}\n"))
        .collect::<String>();
    let (mut world, mut interface, of) = written_in(&says, of_lines());

    let field = interface.buttons[0].rect;
    let is_seen = |at: [f32; 2]| field.at[1] <= at[1] && at[1] < field.at[1] + field.size[1];

    assert!(is_seen(caret(&mut interface)));

    types(&mut world, &mut interface, goes(Toward::First));

    assert!(is_seen(caret(&mut interface)));

    assert!(interface.scrolls(&mut world, field.middle(), 200.0));

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert!(!is_seen(caret(&mut interface)));

    interface.scrolls(&mut world, field.middle(), 1e9);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let past = interface
        .page(&world, of)
        .expect("a page")
        .places
        .nearest_to([field.at[0], field.at[1] + field.size[1] - 2.0]);

    assert_eq!(past, says.len());

    types(&mut world, &mut interface, Stroke::Letter('x'));

    assert!(is_seen(caret(&mut interface)));
    assert!(said(&world, of).starts_with("xline 0"));

    types(&mut world, &mut interface, goes(Toward::PageDown));
    types(&mut world, &mut interface, goes(Toward::Start));

    assert_eq!(
        said(&world, of)[stands_at(&world, &interface)..]
            .lines()
            .next(),
        Some("line 3")
    );
}

#[test]
fn several_lines_are_chosen_copied_and_cut_by_keys_and_by_a_pointer() {
    let (mut world, mut interface, of) = written_in("one\ntwo\nthree", of_lines());

    types(&mut world, &mut interface, goes(Toward::First));
    types(
        &mut world,
        &mut interface,
        Stroke::Goes {
            toward: Toward::Down,
            chooses: true,
        },
    );
    interface.types(&mut world, Stroke::Copies);

    assert_eq!(interface.take_what_is_copied().as_deref(), Some("one\n"));

    let page = interface.page(&world, of).expect("a page");
    let field = interface.buttons[0].rect;
    let high = field.size[1] / OF_FOUR as f32;

    let on = |row: usize, said: usize| {
        [
            page.places.x_of(said),
            field.at[1] + high * (row as f32 + 0.5),
        ]
    };

    interface.presses(&mut world, on(0, 1), false);
    interface.drags(&mut world, on(2, 10));
    interface.lets_go(&mut world);
    interface.types(&mut world, Stroke::Cuts);

    assert_eq!(
        interface.take_what_is_copied().as_deref(),
        Some("ne\ntwo\nth")
    );
    assert_eq!(said(&world, of), "oree");
}

#[test]
fn no_more_is_kept_than_a_field_holds_whatever_is_pasted() {
    let field = Field {
        most: 5,
        ..of_lines()
    };
    let (mut world, mut interface, of) = written_in("a", field);

    types(
        &mut world,
        &mut interface,
        Stroke::Writes("b\nc\nd\ne".into()),
    );
    types(&mut world, &mut interface, Stroke::Breaks);

    assert_eq!(said(&world, of), "ab\nc\n");

    types(&mut world, &mut interface, Stroke::Takes(Taken::Back));

    assert_eq!(said(&world, of), "ab\nc");
}

#[test]
fn what_is_written_from_right_to_left_breaks_into_lines_that_begin_at_the_right() {
    let (mut world, mut interface, of) = written_in(IN_ARABIC, of_lines());

    let field = interface.buttons[0].rect;
    let middle = field.middle()[0];

    types(&mut world, &mut interface, goes(Toward::First));

    let first = caret(&mut interface);

    types(&mut world, &mut interface, goes(Toward::Left));

    let one_on = stands_at(&world, &interface);

    types(&mut world, &mut interface, goes(Toward::Down));
    types(&mut world, &mut interface, goes(Toward::Start));

    let second = caret(&mut interface);
    let begins = stands_at(&world, &interface);

    assert_eq!(one_on, 'ا'.len_utf8());
    assert!(begins > 0);
    assert!(
        first[0] > middle && second[0] > middle,
        "{first:?} {second:?}"
    );
    assert!((first[0] - second[0]).abs() < 12.0, "{first:?} {second:?}");
    assert!(second[1] > first[1]);

    let page = interface.page(&world, of).expect("a page");

    assert!(page.places.runs_left_at(begins));

    types(&mut world, &mut interface, goes(Toward::Right));

    assert!(
        caret(&mut interface)[1] < second[1],
        "past the right end is the line before"
    );
}

#[test]
fn larger_words_make_a_higher_field_that_still_holds_its_caret() {
    let (mut world, mut interface, _) = written_in(LONG, of_lines());
    let before = interface.buttons[0].rect.size[1];

    interface.writes_larger(2.0);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let field = interface.buttons[0].rect;

    assert!(field.size[1] > before * 1.5);

    for toward in [Toward::First, Toward::Down, Toward::Last] {
        types(&mut world, &mut interface, goes(toward));

        let at = caret(&mut interface);

        assert!(
            field.holds([at[0], at[1] + 2.0]),
            "{toward:?} {at:?} {field:?}"
        );
    }
}

#[test]
fn what_is_composed_in_several_lines_stands_where_it_is_written() {
    let (mut world, mut interface, of) = written_in("one\ntwo", of_lines());

    types(&mut world, &mut interface, goes(Toward::Up));

    let before = caret(&mut interface);

    types(
        &mut world,
        &mut interface,
        Stroke::Composes {
            says: "にほ".into(),
            caret: Some([6, 6]),
        },
    );

    let composing = caret(&mut interface);

    assert_eq!(composing[1], before[1]);
    assert!(composing[0] > before[0]);
    assert_eq!(said(&world, of), "one\ntwo");

    types(&mut world, &mut interface, Stroke::Writes("日本".into()));

    assert_eq!(said(&world, of), "one日本\ntwo");
}

#[test]
fn a_secret_and_a_wrong_number_of_lines_end_in_a_field_that_is_sound() {
    for (field, lines) in [
        (
            Field {
                is_secret: true,
                ..of_lines()
            },
            1,
        ),
        (
            Field {
                lines: -3,
                ..Field::default()
            },
            1,
        ),
        (
            Field {
                lines: i32::MAX,
                ..Field::default()
            },
            100,
        ),
    ] {
        assert_eq!(field.shows_lines(), lines);

        let (_, interface, _) = written_in("a", field);

        assert!(interface.buttons[0].rect.size[1].is_finite());
    }
}

#[test]
fn a_reader_is_told_a_field_has_several_lines_and_every_one_of_them() {
    let (mut world, interface, of) = written_in("one\ntwo", of_lines());

    let read = |reading: &Reading| {
        reading
            .parts
            .iter()
            .find(|part| part.id == read_as(of))
            .expect("the field")
            .clone()
    };
    let field = read(&interface.reads(&world, String::new()));

    assert!(matches!(field.is, Is::Field(typed) if typed.is_of_lines));
    assert_eq!(field.says, "one\ntwo");

    let mut interface = interface;

    interface.is_asked(&mut world, of, &Asks::StandsOnIt);

    assert_eq!(interface.over(), Some(of));
}

#[test]
fn a_field_of_lines_is_left_for_what_stands_below_it_once_nothing_is_typed() {
    let (mut world, _, [first, second, _]) = with_a_menu();
    let mut interface = Interface::default();

    world
        .entity_mut(first)
        .insert((of_lines(), Words::default()));
    world.get_mut::<Panel>(first).expect("a panel").wide = Some(300.0);

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.moves(&mut world, Way::Down);
    interface.moves(&mut world, Way::Down);

    assert_eq!(interface.over(), Some(second));
}

fn typed_as_told(world: &World, interface: &Interface, of: Entity) -> Typed {
    let reading = interface.reads(world, String::new());
    let part = reading.part(read_as(of)).expect("the field");

    let Is::Field(typed) = &part.is else {
        panic!("{:?} is no field", part.is);
    };

    typed.clone()
}

fn rows_gone_down(world: &mut World, interface: &mut Interface) -> Vec<usize> {
    types(world, interface, goes(Toward::First));

    let mut begin = Vec::new();
    let mut before = 0;

    loop {
        types(world, interface, goes(Toward::Down));
        types(world, interface, goes(Toward::Start));

        let at = stands_at(world, interface);

        if at == before {
            return begin;
        }

        begin.push(at);
        before = at;
    }
}

fn rows_told_as_gone_through(says: &str) -> Vec<usize> {
    let (mut world, mut interface, of) = written_in(says, of_lines());

    let told = typed_as_told(&world, &interface, of).rows_begin;

    assert_eq!(told, rows_gone_down(&mut world, &mut interface), "{says:?}");

    told
}

#[test]
fn a_line_wider_than_the_field_tells_its_rows_at_the_bytes_up_and_down_go_by() {
    let begin = rows_told_as_gone_through(LONG);

    assert!(begin.len() >= 2, "{begin:?}");
    assert!(
        begin.iter().all(|at| LONG[..*at].ends_with(' ')),
        "{begin:?}"
    );
}

#[test]
fn a_break_a_person_made_and_a_wrap_are_both_rows_of_one_text() {
    let says = format!("{LONG}\nshort");

    let begin = rows_told_as_gone_through(&says);

    assert!(begin.len() >= 3, "{begin:?}");
    assert_eq!(begin.last(), Some(&(LONG.len() + 1)));
}

#[test]
fn an_empty_line_and_a_last_line_left_empty_are_rows_of_their_own() {
    assert_eq!(rows_told_as_gone_through("a\n\nb"), [2, 3]);
    assert_eq!(rows_told_as_gone_through("a\n"), [2]);
    assert_eq!(rows_told_as_gone_through("one"), [0; 0]);
}

#[test]
fn a_wrapped_line_that_runs_from_the_right_tells_its_rows() {
    let begin = rows_told_as_gone_through(IN_ARABIC);

    assert!(begin.len() >= 2, "{begin:?}");
}

#[test]
fn rows_of_letters_of_several_bytes_begin_between_letters() {
    let says = "müde Füße über größere Höhen ".repeat(4);

    let begin = rows_told_as_gone_through(&says);

    assert!(begin.len() >= 2, "{begin:?}");
    assert!(
        begin.iter().all(|at| says.is_char_boundary(*at)),
        "{begin:?}"
    );
}

#[test]
fn a_field_made_wider_tells_fewer_rows() {
    let (mut world, mut interface, of) = written_in(LONG, of_lines());

    let narrow = typed_as_told(&world, &interface, of).rows_begin.len();

    world.get_mut::<Panel>(of).expect("a panel").wide = Some(900.0);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let wide = typed_as_told(&world, &interface, of).rows_begin.len();

    assert!(wide < narrow, "{wide} {narrow}");
}

#[test]
fn a_field_of_one_line_a_hidden_one_and_one_that_shows_its_hint_tell_no_rows() {
    let hinted = Field {
        hint: LONG.to_owned(),
        ..of_lines()
    };
    let hidden = Field {
        is_secret: true,
        ..of_lines()
    };

    for (says, field) in [(LONG, Field::default()), (LONG, hidden), ("", hinted)] {
        let (world, interface, of) = written_in(says, field);

        assert_eq!(
            typed_as_told(&world, &interface, of).rows_begin,
            [0; 0],
            "{says:?}"
        );
    }
}
