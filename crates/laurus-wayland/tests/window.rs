use std::{
    num::NonZeroU32,
    os::unix::net::UnixStream,
    path::PathBuf,
    time::{Duration, Instant},
};

use laurus_platform::{
    Board, Decorations, Event, Extent, Key, Position, Request, Scale, Size, Surrounding, Wait,
    Window as _, Writing,
};
use laurus_wayland::{Error, Window};

use crate::{
    hosted::Compositor,
    killed::{Hosting, takes_what_it_hosted_with_it},
    witness::Carrier,
};

pub const SETTLES_WITHIN: Duration = Duration::from_secs(10);
pub const EACH_WAIT: Duration = Duration::from_millis(50);

pub fn request(width: u32, height: u32) -> Request {
    Request {
        title: "laurus window test".to_owned(),
        application: "laurus.test".to_owned(),
        extent: Extent::new(
            NonZeroU32::new(width).expect("a width"),
            NonZeroU32::new(height).expect("a height"),
        ),
        least: None,
        fills_the_screen: false,
        screen: None,
        is_a_game: false,
        icon: Vec::new(),
        decorations: Decorations::ByTheCompositor,
        letters: None,
    }
}

#[test]
fn a_window_whose_name_has_a_null_in_it_opens_all_the_same() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let named = Request {
        title: "a\0 game\0".to_owned(),
        application: "\0laurus.test".to_owned(),
        ..request(640, 480)
    };

    let mut window = Window::open_over(compositor.connection(), &named).expect("a window");

    seen_within(&mut window, |event| matches!(event, Event::Resized { .. }));
}

fn parts(parts: u32) -> Scale {
    Scale::of_parts(NonZeroU32::new(parts).expect("a scale"))
}

pub fn seen_within(window: &mut Window, wanted: impl Fn(&Event) -> bool) -> Vec<Event> {
    let began = Instant::now();
    let mut seen = Vec::new();

    while !seen.iter().any(&wanted) {
        assert!(began.elapsed() < SETTLES_WITHIN, "only saw {seen:?}");

        window
            .pump(Wait::UpTo(EACH_WAIT), &mut seen)
            .expect("a living connection");
    }

    seen
}

#[test]
fn a_window_opens_at_the_size_asked_for_and_says_so_first() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(800, 600)).expect("a window");
    let mut events = Vec::new();

    window
        .pump(Wait::Not, &mut events)
        .expect("a living connection");

    assert_eq!(
        window.size(),
        Size {
            width: 800,
            height: 600
        }
    );
    assert_eq!(window.scale(), Scale::ONE);
    assert_eq!(
        events.first(),
        Some(&Event::Resized {
            size: Size {
                width: 800,
                height: 600
            },
            scale: Scale::ONE,
        })
    );
}

#[test]
fn a_window_on_a_fractionally_scaled_output_is_sized_in_its_pixels() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(800, 600)).expect("a window");

    window.blank().expect("a blank window");

    let scaled = Event::Resized {
        size: Size {
            width: 1200,
            height: 900,
        },
        scale: parts(180),
    };
    let seen = seen_within(&mut window, |event| *event == scaled);

    assert_eq!(window.scale(), parts(180), "{seen:?}");
    assert_eq!(
        window.size(),
        Size {
            width: 1200,
            height: 900
        }
    );
}

#[test]
fn a_window_fills_the_screen_and_goes_back_to_the_size_it_had() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let asked_for = Size {
        width: 640,
        height: 480,
    };
    let is_of = |size: Size| move |event: &Event| matches!(event, Event::Resized { size: now, .. } if *now == size);

    let mut window = Window::open_over(
        compositor.connection(),
        &Request {
            fills_the_screen: true,
            screen: None,
            ..request(640, 480)
        },
    )
    .expect("a window");

    let whole = window.size();

    assert!(window.fills_the_screen());
    assert!(whole.width > asked_for.width, "{whole:?}");

    window.blank().expect("a blank window");
    window.fill_the_screen(false);
    seen_within(&mut window, is_of(asked_for));

    assert!(!window.fills_the_screen());

    window.fill_the_screen(true);
    seen_within(&mut window, is_of(whole));

    assert!(window.fills_the_screen());
}

#[test]
fn a_blank_window_is_mapped_and_given_the_keyboard() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    window.blank().expect("a blank window");

    let seen = seen_within(&mut window, |event| *event == Event::Focused(true));

    assert!(!seen.contains(&Event::CloseRequested), "{seen:?}");
    assert_eq!(window.typed_by(Key::Digit7), Some('7'));
    assert_eq!(window.typed_by(Key::ShiftLeft), None);
}

#[test]
fn pictures_are_told_by_their_numbers_to_be_seen_and_when_on_our_own_clock() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    window.blank().expect("map the window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    let mut before = None;

    for _ in 0..3 {
        let asked = Instant::now();
        let asked_for = window.ask_when_the_next_picture_is_seen();

        window.blank().expect("a blank window");

        let seen = seen_within(&mut window, |event| matches!(event, Event::Seen { .. }));
        let told = seen.iter().find_map(|event| match event {
            Event::Seen {
                picture,
                at,
                refresh,
            } => Some((*picture, *at, *refresh)),
            _ => None,
        });

        let Some((picture, at, Some(refresh))) = told else {
            panic!("{seen:?}");
        };

        assert_eq!(picture, asked_for);
        assert!(before.is_none_or(|before| before < picture));
        assert_eq!(refresh.as_millis(), 16);
        assert!(at >= asked && at <= Instant::now() + refresh, "{seen:?}");

        before = Some(picture);
    }
}

#[test]
fn a_pointer_asked_for_and_let_go_costs_the_window_nothing() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    for held in [true, true, false, false, true] {
        window.hold_the_pointer(held);
        window
            .pump(Wait::UpTo(EACH_WAIT), &mut Vec::new())
            .expect("a living connection");
    }
}

#[test]
fn a_window_that_takes_text_is_heard_by_a_compositor_with_no_input_method_and_hears_nothing() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let writing = |x: f64, is_secret: bool| Writing {
        caret: Position { x, y: 40.0 },
        high: 30.0,
        is_of_lines: false,
        is_secret,
        around: Some(Surrounding::of(&"日本".repeat(2000), 6000, 5000)),
    };
    let opened = || {
        let mut window =
            Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

        window.blank().expect("a blank window");
        seen_within(&mut window, |event| *event == Event::Focused(true));

        window
    };
    let mut seen = Vec::new();

    let mut first = opened();

    for wanted in [
        Some(writing(10.0, false)),
        Some(writing(20.0, false)),
        Some(writing(20.0, true)),
        None,
        Some(writing(1e12, false)),
    ] {
        first.takes_text(wanted);
        first
            .pump(Wait::UpTo(EACH_WAIT), &mut seen)
            .expect("a living connection");
    }

    let mut second = opened();

    second.takes_text(Some(writing(-5.0, false)));
    drop(second);
    seen.extend(seen_within(&mut first, |event| {
        *event == Event::Focused(true)
    }));
    first.takes_text(Some(writing(10.0, false)));
    first
        .pump(Wait::UpTo(EACH_WAIT), &mut seen)
        .expect("a living connection");

    assert!(
        !seen
            .iter()
            .any(|event| matches!(event, Event::Composing { .. } | Event::Written { .. })),
        "{seen:?}"
    );
}

#[test]
fn a_pump_that_does_not_wait_returns_at_once_with_nothing_new() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");
    let mut events = Vec::new();

    window
        .pump(Wait::Not, &mut events)
        .expect("a living connection");
    events.clear();

    let began = Instant::now();

    window
        .pump(Wait::Not, &mut events)
        .expect("a living connection");

    assert!(began.elapsed() < Duration::from_millis(500));
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn a_compositor_that_went_away_is_an_error_and_not_a_hang() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    drop(compositor);

    let began = Instant::now();
    let mut events = Vec::new();
    let mut ended = None;

    while ended.is_none() && began.elapsed() < SETTLES_WITHIN {
        ended = window.pump(Wait::UpTo(EACH_WAIT), &mut events).err();
    }

    assert!(
        matches!(
            ended,
            Some(Error::Connection { .. } | Error::Dispatch { .. })
        ),
        "{ended:?}"
    );
}

#[test]
fn a_socket_nothing_answers_on_is_no_session() {
    let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");

    drop(theirs);

    let refused = Window::open_over(ours, &request(640, 480));

    assert!(
        matches!(
            refused,
            Err(Error::NoSession { .. } | Error::Globals { .. })
        ),
        "{:?}",
        refused.err()
    );
}

#[test]
fn a_hosted_compositor_leaves_nothing_in_the_runtime_folder() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let window = Window::open_over(compositor.connection(), &request(640, 480));
    let left = compositor.left_in_the_runtime_folder();
    let were_there = left.iter().filter(|left| left.exists()).count();

    assert!(window.is_ok(), "{:?}", window.err());
    assert!(were_there >= 3, "only {were_there} of {left:?} were there");

    drop(window);
    drop(compositor);

    let remain: Vec<_> = left.iter().filter(|left| left.exists()).collect();

    assert!(remain.is_empty(), "{remain:?}");
}

#[test]
fn a_hosted_compositor_is_gone_with_a_test_that_is_killed() {
    takes_what_it_hosted_with_it(
        "window::a_hosted_compositor_is_gone_with_a_test_that_is_killed",
        || {
            let compositor = Compositor::hosted("1")?;
            let mut left = compositor.left_in_the_runtime_folder().to_vec();

            let socket = left[0].file_name().expect("a socket").to_string_lossy();
            let marked = socket.into_owned();

            left.retain(|path| path.exists());
            left.push(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(&marked));

            Some(Hosting {
                server: compositor,
                marked,
                left,
            })
        },
    );
}

fn settle(windows: &mut [&mut Window]) {
    for _ in 0..10 {
        for window in windows.iter_mut() {
            window
                .pump(Wait::UpTo(Duration::from_millis(5)), &mut Vec::new())
                .expect("a living connection");
        }
    }
}

fn pasted(board: Board, into: &mut Window, from: &mut Window) -> String {
    let began = Instant::now();

    into.ask_to_paste(board);

    loop {
        if let Some(text) = into.take_what_was_pasted(board) {
            return text;
        }

        assert!(began.elapsed() < SETTLES_WITHIN, "nothing was pasted");

        settle(&mut [&mut *into, &mut *from]);
    }
}

#[test]
fn what_one_window_copies_is_pasted_into_another_and_into_itself() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let opened = || {
        let mut window =
            Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

        window.blank().expect("a blank window");
        seen_within(&mut window, |event| *event == Event::Focused(true));

        window
    };
    let long = "zażółć gęślą jaźń 🌍\n".repeat(40_000);

    let mut first = opened();

    first.ask_to_paste(Board::Clipboard);

    assert_eq!(first.take_what_was_pasted(Board::Clipboard), None);

    first.copy(Board::Clipboard, &long);
    settle(&mut [&mut first]);

    let mut second = opened();

    assert!(pasted(Board::Clipboard, &mut second, &mut first) == long);
    assert!(pasted(Board::Clipboard, &mut first, &mut second) == long);

    second.copy(Board::Clipboard, "second");
    settle(&mut [&mut second, &mut first]);

    let mut third = opened();

    assert_eq!(pasted(Board::Clipboard, &mut third, &mut second), "second");
}

fn picture_pasted(into: &mut Window, from: &mut Carrier) -> Vec<u8> {
    let began = Instant::now();

    into.ask_to_paste(Board::Clipboard);

    loop {
        if let Some(picture) = into.take_the_picture_pasted() {
            return picture;
        }

        assert!(began.elapsed() < SETTLES_WITHIN, "nothing was pasted");

        settle(&mut [&mut *into]);
        from.goes_on();
    }
}

#[test]
fn a_picture_copied_elsewhere_is_pasted_whole_and_words_copied_beside_one_are_pasted_instead() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let picture = (0..200_000_u32)
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();

    let mut carrier = Carrier::of(compositor.connection());

    carrier.copies(&["image/bmp", "image/png"], &picture);

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    assert!(picture_pasted(&mut window, &mut carrier) == picture);
    assert_eq!(window.take_what_was_pasted(Board::Clipboard), None);
    assert_eq!(window.take_the_picture_pasted(), None);

    drop((window, carrier));

    let mut carrier = Carrier::of(compositor.connection());

    carrier.copies(&["image/png", "text/plain;charset=utf-8"], b"words");

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));
    window.ask_to_paste(Board::Clipboard);

    let began = Instant::now();
    let words = loop {
        if let Some(words) = window.take_what_was_pasted(Board::Clipboard) {
            break words;
        }

        assert!(began.elapsed() < SETTLES_WITHIN, "nothing was pasted");

        settle(&mut [&mut window]);
        carrier.goes_on();
    };

    assert_eq!(words, "words");
    assert_eq!(window.take_the_picture_pasted(), None);
}

#[test]
fn what_one_window_selects_is_pasted_into_another_and_into_itself_apart_from_the_clipboard() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let opened = || {
        let mut window =
            Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

        window.blank().expect("a blank window");
        seen_within(&mut window, |event| *event == Event::Focused(true));

        window
    };
    let long = "zażółć gęślą jaźń 🌍\n".repeat(40_000);

    let mut first = opened();

    first.ask_to_paste(Board::Primary);

    assert_eq!(first.take_what_was_pasted(Board::Primary), None);

    first.copy(Board::Primary, &long);
    first.copy(Board::Clipboard, "copied");
    settle(&mut [&mut first]);

    let mut second = opened();

    assert!(pasted(Board::Primary, &mut second, &mut first) == long);
    assert!(pasted(Board::Primary, &mut first, &mut second) == long);
    assert_eq!(pasted(Board::Clipboard, &mut second, &mut first), "copied");

    second.copy(Board::Primary, "second");
    settle(&mut [&mut second, &mut first]);

    let mut third = opened();

    assert_eq!(pasted(Board::Primary, &mut third, &mut second), "second");
    assert_eq!(pasted(Board::Clipboard, &mut third, &mut first), "copied");
}
