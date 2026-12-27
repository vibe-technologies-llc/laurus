use std::{
    fs, thread,
    time::{Duration, Instant},
};

use egui::accesskit::Action;
use laurus_platform::{Key, Modifiers, Press};
use laurus_scene::Clock;

use super::{
    CONTROL, Driven, FRAME,
    aloud::{SHIFT, labels, one_that_starts},
    id, key_event,
    looks::WINDOWS,
};
use crate::{
    bench::Ask,
    editor::Editor,
    log::Messages,
    panels::scripts::{
        ALL_THE_MARKS, THE_CALLS, THE_MARKS, TYPED_ANEW, WHAT_IS_HELD, WHAT_IT_ASKS_FIRST,
    },
};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.cart]
script.file = \"scripts/cart.rhai\"

[entities.wagon]
script.file = \"scripts/cart.rhai\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const CART: &str = "scripts/cart.rhai";
const HELPS: &str = "scripts/helps.rhai";
const GOES: &str = "use \"scripts/helps.rhai\";
let steps = 0;

fn each_frame(seconds) {
    steps += 1;
    let far = farther(steps);
    me.place = #{ at: vec(far, 0, 0) };
}
";
const HELPS_IT: &str = "fn farther(by) {
    let whole = by * 2;
    whole + 1
}
";
const WHERE_IT_COUNTS: usize = 5;
const WHERE_IT_CALLS: usize = 6;
const WHERE_IT_IS_PUT: usize = 7;
const ONE_THAT_WAITS: &str = "laurus-attended";
const LONGEST: Duration = Duration::from_secs(10);
const LONGEST_A_JOINED_THREAD_IS_LISTED: Duration = Duration::from_secs(1);
const BETWEEN_FRAMES: Duration = Duration::from_millis(20);
const FRAMES_IT_STANDS_FOR: usize = 50;

impl Driven {
    fn with_two_carts(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::create_dir_all(folder.join("scripts")).expect("a folder");
            fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
            fs::write(folder.join(CART), GOES).expect("a script");
            fs::write(folder.join(HELPS), HELPS_IT).expect("a script");
        })
    }

    fn goes_to_line(&mut self, line: usize) {
        let tab = self.editor.bench.scripts.front_mut().expect("a script");
        let begins = tab.begins_at(line);

        tab.selects = Some(begins..begins);
        self.frame(&[]);
        self.frame(&[]);
    }

    pub fn marks_line(&mut self, line: usize) {
        self.goes_to_line(line);
        self.press(Key::F9);
    }

    fn marked_lines(&self) -> Vec<usize> {
        let tab = self.editor.bench.scripts.front().expect("a script");

        tab.marked().iter().map(|mark| mark.line).collect()
    }

    fn stood_at(&self) -> Option<(String, usize)> {
        let stood = self.editor.bench.scripts.stood.as_ref()?;
        let level = stood.looked_at()?;

        Some((level.function.clone(), level.line))
    }

    fn whose(&self) -> &str {
        let stood = self.editor.bench.scripts.stood.as_ref();

        stood.expect("it stands").whose()
    }

    fn held(&self, name: &str) -> String {
        let stood = self.editor.bench.scripts.stood.as_ref();
        let level = stood.and_then(|stood| stood.looked_at());
        let holds = &level.expect("it stands").holds;

        holds
            .iter()
            .find(|shown| shown.name == name)
            .map(|shown| shown.says.clone())
            .unwrap_or_else(|| panic!("{name} is not among {holds:?}"))
    }

    fn clock(&self) -> Clock {
        *self.stage.game.world.resource::<Clock>()
    }

    fn place_of_an_entity(&self, word: &str) -> f64 {
        self.stage
            .standing_of(&id(word))
            .map_or(0.0, |stands| stands.at.x)
    }

    pub fn plays_until_it_stands(&mut self) {
        self.press(Key::F5);
        self.waits_for(|driven| driven.stood_at().is_some());
    }

    fn waits_for(&mut self, holds: impl Fn(&Self) -> bool) {
        for _ in 0..LONGEST.as_millis() / BETWEEN_FRAMES.as_millis() {
            if holds(self) {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
            self.frame(&[]);
        }

        panic!("it never came, among {:?}", self.said());
    }

    fn standing_at_a_mark(named: &str, line: usize) -> Option<Self> {
        starts_the_pool_of_workers_from_here();

        let mut driven = Self::with_two_carts(named)?;

        driven.editor.opens_a_script(CART).expect("a script");
        driven.frame(&[]);
        driven.marks_line(line);
        driven.plays_until_it_stands();

        Some(driven)
    }
}

fn starts_the_pool_of_workers_from_here() {
    rayon::current_num_threads();
}

fn is_the_thread_there() -> bool {
    let threads = fs::read_dir("/proc/self/task").expect("the threads of this program");

    threads
        .filter_map(|thread| fs::read_to_string(thread.ok()?.path().join("comm")).ok())
        .any(|named| ONE_THAT_WAITS.starts_with(named.trim()))
}

fn is_the_thread_gone() -> bool {
    let began = Instant::now();

    while is_the_thread_there() {
        if began.elapsed() > LONGEST_A_JOINED_THREAD_IS_LISTED {
            return false;
        }

        thread::yield_now();
    }

    true
}

#[test]
fn a_game_stands_still_at_a_mark_is_shown_stepped_through_and_goes_on_with_no_jump_of_its_clock() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands", WHERE_IT_COUNTS) else {
        return;
    };

    assert_eq!(driven.marked_lines(), [WHERE_IT_COUNTS]);
    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_COUNTS))
    );
    assert_eq!(driven.whose(), "cart");
    assert_eq!(driven.held("steps"), "0");
    assert!(driven.finds(THE_CALLS).is_some(), "{:?}", driven.said());
    assert!(driven.finds("each_frame of cart").is_some());
    assert!(driven.finds("steps").is_some());

    let stood_since = driven.clock();

    for _ in 0..FRAMES_IT_STANDS_FOR {
        driven.frame(&[]);
    }

    assert_eq!(driven.clock(), stood_since);
    assert_eq!(driven.whose(), "cart");

    driven.press(Key::F10);

    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_CALLS))
    );
    assert_eq!(driven.held("steps"), "1");

    driven.press(Key::F11);

    assert_eq!(driven.stood_at(), Some(("farther".to_owned(), 2)));
    assert_eq!(driven.held("by"), "1");

    let front = driven.editor.bench.scripts.front().expect("a script");

    assert!(front.path.ends_with(HELPS));

    driven.press_with(SHIFT, Key::F11);

    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_CALLS))
    );

    driven.press(Key::F10);

    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_IS_PUT))
    );
    assert_eq!(driven.held("far"), "3");

    driven.press(Key::F5);

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.whose(), "wagon");

    driven.goes_to_line(WHERE_IT_COUNTS);
    driven.press(Key::F9);

    assert!(driven.marked_lines().is_empty());

    driven.press(Key::F5);

    assert_eq!(driven.stood_at(), None);
    assert!(driven.editor.bench.plays);

    driven.frame(&[]);
    driven.frame(&[]);

    let now = driven.clock();
    let frames = u32::try_from(now.frames - stood_since.frames).expect("a few frames");

    assert!((1..=4).contains(&frames), "{frames}");
    assert_eq!(
        now.since_the_start - stood_since.since_the_start,
        FRAME * frames
    );
    assert!(now.steps - stood_since.steps <= u64::from(frames) + 1);
    assert!(driven.place_of_an_entity("cart") >= 3.0);
}

#[test]
fn a_game_that_stands_still_is_stopped_and_played_again_and_no_thread_is_left() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-stopped", WHERE_IT_COUNTS) else {
        return;
    };

    assert!(is_the_thread_there());

    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);
    assert_eq!(driven.stood_at(), None);
    assert!(is_the_thread_gone());

    driven.plays_until_it_stands();

    assert_eq!(driven.held("steps"), "0");
    assert!(is_the_thread_there());

    let path = driven.folder.join("scene.toml");

    driven.opens(&path);

    assert_eq!(driven.stood_at(), None);
    assert!(!driven.editor.bench.plays);
    assert!(is_the_thread_gone());

    driven.plays_until_it_stands();
    driven.editor.bench.asks.push(Ask::Close);
    driven.frame(&[]);

    assert_eq!(driven.stood_at(), None);

    driven.opens(&path);

    assert!(is_the_thread_gone());

    driven.plays_until_it_stands();
    drop(driven);

    assert!(is_the_thread_gone());
}

#[test]
fn a_script_saved_while_the_game_stands_in_it_is_run_on_and_its_marks_go_with_their_lines() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-saved", WHERE_IT_IS_PUT) else {
        return;
    };

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");
    let before = tab.text.clone();

    tab.text = before.replace("steps += 1;", "// one more\n    steps += 10;");
    tab.changed_from(before, 0, 0.0, true);
    driven.frame(&[]);

    assert_eq!(driven.marked_lines(), [WHERE_IT_IS_PUT + 1]);
    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_IS_PUT))
    );

    driven.editor.bench.asks.push(Ask::SaveScript);
    driven.frame(&[]);
    driven.waits_for(|driven| {
        driven.stood_at() == Some(("each_frame".to_owned(), WHERE_IT_IS_PUT + 1))
    });

    assert!(driven.held("steps").parse::<i64>().expect("a number") > 10);
}

#[test]
fn what_a_mark_asks_first_is_typed_holds_the_game_to_one_entity_and_is_said_where_it_makes_no_sense()
 {
    let Some(mut driven) = Driven::with_two_carts("stands-asked") else {
        return;
    };

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.goes_to_line(WHERE_IT_COUNTS);
    driven.press_with(SHIFT, Key::F9);
    driven.types("me.id == \"wagon\"");
    driven.press(Key::Enter);
    driven.plays_until_it_stands();

    assert_eq!(driven.whose(), "wagon");

    driven.press(Key::F5);

    driven.waits_for(|driven| driven.stood_at().is_some());

    assert_eq!(driven.whose(), "wagon");

    driven.goes_to_line(WHERE_IT_COUNTS);
    driven.press_with(SHIFT, Key::F9);
    driven.press_with_control(Key::KeyA);
    driven.types("nothing_of_that_name > 1");
    driven.press(Key::Escape);

    assert!(driven.editor.bench.plays);

    let asked = |driven: &Driven| {
        let tab = driven.editor.bench.scripts.front().expect("a script");
        let mark = tab.mark_at(WHERE_IT_COUNTS).expect("a mark");

        mark.only_if().map(str::to_owned)
    };

    assert_eq!(asked(&driven).as_deref(), Some("me.id == \"wagon\""));

    driven.press_with(SHIFT, Key::F9);
    driven.press_with_control(Key::KeyA);
    driven.types("nothing_of_that_name > 1");
    driven.press(Key::Enter);

    assert_eq!(asked(&driven).as_deref(), Some("nothing_of_that_name > 1"));

    driven.press(Key::F5);

    driven.waits_for(|driven| {
        driven
            .said()
            .iter()
            .any(|said| said.starts_with("What the mark asks first: "))
    });

    assert_eq!(driven.stood_at(), None);
    assert!(driven.editor.bench.scripts.hears_no_faults());
}

#[test]
fn marks_are_kept_between_sessions_as_the_file_has_their_lines_and_are_not_written_in_the_project()
{
    let Some(mut driven) = Driven::with_two_carts("stands-kept") else {
        return;
    };

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.marks_line(WHERE_IT_COUNTS);
    driven.marks_line(WHERE_IT_IS_PUT);
    driven.press_with(SHIFT, Key::F9);
    driven.types("steps > 3");
    driven.press(Key::Enter);

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");
    let before = tab.text.clone();

    tab.text.insert_str(0, "// not saved\n");
    tab.changed_from(before, 0, 0.0, true);

    assert_eq!(
        driven.marked_lines(),
        [WHERE_IT_COUNTS + 1, WHERE_IT_IS_PUT + 1]
    );

    driven.editor.remembers();

    let folders = driven.editor.bench.folders.clone();
    let mut again = Editor::new(Messages::default(), folders).remembering();

    let kept: Vec<(String, usize, Option<String>)> = again
        .bench
        .scripts
        .marks_as_saved()
        .into_iter()
        .map(|(path, mark)| {
            let file = path.file_name().expect("a name").to_string_lossy();

            (
                file.into_owned(),
                mark.line,
                mark.only_if().map(str::to_owned),
            )
        })
        .collect();

    assert_eq!(
        kept,
        [
            ("cart.rhai".to_owned(), WHERE_IT_COUNTS, None),
            (
                "cart.rhai".to_owned(),
                WHERE_IT_IS_PUT,
                Some("steps > 3".to_owned())
            ),
        ]
    );
    assert_eq!(
        fs::read_to_string(driven.folder.join(CART)).expect("a script"),
        GOES
    );
    assert_eq!(
        fs::read_to_string(driven.folder.join("scene.toml")).expect("a scene"),
        SCENE
    );
}

#[test]
fn a_line_is_marked_by_the_pointer_in_the_margin_where_something_runs_and_nowhere_else() {
    let Some(mut driven) = Driven::with_two_carts("stands-margin") else {
        return;
    };

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);

    let number = |driven: &Driven, line: usize| {
        let found = driven.finds(&line.to_string());
        let mut at = found.expect("the number of the line");

        at.x -= 12.0;
        at
    };

    driven.click(number(&driven, WHERE_IT_CALLS));
    driven.frame(&[]);

    assert_eq!(driven.marked_lines(), [WHERE_IT_CALLS]);

    driven.click(number(&driven, WHERE_IT_CALLS));
    driven.frame(&[]);

    assert!(driven.marked_lines().is_empty());

    driven.click(number(&driven, 4));
    driven.frame(&[]);

    assert_eq!(driven.marked_lines(), [WHERE_IT_COUNTS]);

    driven.click(number(&driven, 1));
    driven.frame(&[]);

    assert_eq!(driven.marked_lines(), [WHERE_IT_COUNTS]);
    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.starts_with("No line 1 or after it"))
    );
}

#[test]
fn where_a_game_stands_is_told_and_gone_through_by_keys_alone() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-aloud", WHERE_IT_CALLS) else {
        return;
    };

    driven.press(Key::F11);
    driven.reads();

    let told = driven.reads();
    let said = super::aloud::labels(&told);

    for named in [
        "Run on",
        "Go to the next line",
        "Go into the call",
        "Go out of the call",
        THE_CALLS,
        WHAT_IS_HELD,
        "Stands still at line 2 of scripts/helps.rhai, in each_frame of cart",
        "farther: scripts/helps.rhai:2",
        "each_frame: scripts/cart.rhai:6",
        "by: 1",
        "me: cart, open",
    ] {
        assert!(said.contains(&named), "{named} is not among {said:?}");
    }

    driven.asks_of("each_frame: scripts/cart.rhai", Action::Focus);
    driven.frame(&[]);

    assert_eq!(driven.stands_on(), "each_frame: scripts/cart.rhai:6");
    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_CALLS))
    );
    assert_eq!(driven.held("steps"), "1");

    driven.asks_of(THE_CALLS, Action::Focus);
    driven.press(Key::ArrowUp);
    driven.frame(&[]);

    assert_eq!(driven.stood_at(), Some(("farther".to_owned(), 2)));

    driven.asks_of("me: cart", Action::Focus);

    assert_eq!(driven.stands_on(), "me: cart, open");

    driven.press(Key::ArrowLeft);

    assert_eq!(driven.stands_on(), "me: cart, closed");

    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);

    assert!(driven.stands_on().starts_with("script"));

    driven.press(Key::Escape);
    driven.goes_to_line(2);
    driven.press_with(SHIFT, Key::F9);

    assert_eq!(driven.stands_on(), WHAT_IT_ASKS_FIRST);
}

#[test]
fn nothing_said_where_a_game_stands_is_cut_short_and_all_of_it_has_a_name() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-cut-short", WHERE_IT_CALLS) else {
        return;
    };

    driven.press(Key::F11);
    driven.marks_line(2);

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            driven.finds("whole").is_some() || driven.finds("by").is_some(),
            "{:?} at {size:?} times {scale}",
            driven.said()
        );
        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }

    driven.stops_only_at_what_has_a_name("where a game stands");
}

#[test]
fn a_key_held_as_the_game_stood_still_is_let_go_and_the_game_has_the_keys_again_as_it_runs_on() {
    let Some(mut driven) = Driven::with_two_carts("stands-keys") else {
        return;
    };

    driven.press(Key::F5);

    assert!(driven.editor.is_in_the_game);

    driven.frame(&[key_event(Key::KeyW, Press::Pressed)]);
    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");

    tab.marks(WHERE_IT_COUNTS);
    driven.waits_for(|driven| driven.stood_at().is_some());

    assert!(!driven.editor.is_in_the_game);

    let heard = driven.frame(&[]).heard;

    assert!(!heard.contains(&key_event(Key::KeyW, Press::Pressed)));

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");

    tab.marks_or_not(WHERE_IT_COUNTS);
    driven.frame(&[]);
    driven.press(Key::F5);

    assert_eq!(driven.stood_at(), None);
    assert!(driven.editor.is_in_the_game);
}

#[test]
fn a_game_at_a_mark_is_neither_held_nor_led_on_and_the_debugger_stays_in_charge() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-unheld", WHERE_IT_COUNTS) else {
        return;
    };

    let stood = driven.stood_at();

    driven.press_with(CONTROL, Key::F5);
    driven.press_with(
        Modifiers {
            shift: true,
            ..CONTROL
        },
        Key::F5,
    );

    assert!(!driven.editor.bench.is_held);
    assert!(!driven.stage.is_held());
    assert_eq!(driven.stood_at(), stood);
}

#[test]
fn a_step_that_meets_a_mark_stands_there_and_is_held_once_it_has_run_on() {
    let Some(mut driven) = Driven::with_two_carts("stands-stepped-into") else {
        return;
    };

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.press(Key::F5);
    driven.press_with(CONTROL, Key::F5);
    driven.marks_line(WHERE_IT_COUNTS);
    driven.press_with(
        Modifiers {
            shift: true,
            ..CONTROL
        },
        Key::F5,
    );
    driven.waits_for(|driven| driven.stood_at().is_some());

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");

    tab.marks_or_not(WHERE_IT_COUNTS);
    driven.frame(&[]);
    driven.press(Key::F5);

    assert_eq!(driven.stood_at(), None);
    assert!(driven.stage.is_held());
    assert!(!driven.editor.is_in_the_game);

    let held = driven.clock();

    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.clock(), held);
}

impl Driven {
    fn types_anew(&mut self, typed: &str) {
        self.press_with_control(Key::KeyA);
        self.types(typed);
        self.press(Key::Enter);
        self.frame(&[]);
    }

    fn types_anew_the_first_held(&mut self, typed: &str) {
        self.asks_of(WHAT_IS_HELD, Action::Focus);
        self.press(Key::Home);
        self.press(Key::Enter);

        assert!(
            self.stands_on().starts_with(TYPED_ANEW),
            "{}",
            self.stands_on()
        );

        self.types_anew(typed);
    }

    fn told(&mut self) -> Vec<String> {
        self.reads();

        let told = self.reads();

        labels(&told).into_iter().map(str::to_owned).collect()
    }

    fn marks_of_every_script(&mut self) -> Vec<(String, usize)> {
        self.editor
            .bench
            .scripts
            .marks_as_saved()
            .into_iter()
            .map(|(path, mark)| {
                let file = path.file_name().expect("a name").to_string_lossy();

                (file.into_owned(), mark.line)
            })
            .collect()
    }

    fn marked_in_both_and_closed(named: &str) -> Option<Self> {
        let mut driven = Self::with_two_carts(named)?;

        driven.editor.opens_a_script(HELPS).expect("a script");
        driven.frame(&[]);
        driven.marks_line(2);
        driven.editor.opens_a_script(CART).expect("a script");
        driven.frame(&[]);
        driven.marks_line(WHERE_IT_IS_PUT);
        driven.marks_line(WHERE_IT_COUNTS);
        driven.editor.bench.scripts.closes_all();
        driven.editor.opens_a_script(CART).expect("a script");
        driven
            .editor
            .bench
            .scripts
            .closes(&driven.folder.join(CART));
        driven.editor.opens_a_script(HELPS).expect("a script");
        driven.frame(&[]);

        Some(driven)
    }

    fn opens_the_list_of_marks(&mut self) {
        let header = self
            .finds(&format!("{THE_MARKS} (3)"))
            .expect("the header of the marks");

        self.click(header);
        self.frame(&[]);
        self.frame(&[]);
    }

    fn front_is(&self, file: &str) -> bool {
        self.editor
            .bench
            .scripts
            .front()
            .is_some_and(|tab| tab.path.ends_with(file))
    }
}

#[test]
fn a_value_typed_where_the_game_stands_is_what_the_script_goes_on_with() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-set", WHERE_IT_COUNTS) else {
        return;
    };

    let since = driven.clock();

    driven.types_anew_the_first_held("100");

    assert_eq!(driven.held("steps"), "100");
    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_COUNTS))
    );
    assert_eq!(driven.clock(), since);

    driven.press(Key::F10);

    assert_eq!(driven.held("steps"), "101");
}

#[test]
fn a_value_that_is_not_of_its_kind_is_refused_in_words_and_escape_leaves_it_as_it_was() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-set-wrong", WHERE_IT_COUNTS) else {
        return;
    };

    driven.types_anew_the_first_held("1.5");

    assert_eq!(driven.held("steps"), "0");
    assert!(driven.stands_on().starts_with(TYPED_ANEW));
    assert!(driven.finds("Not a whole number").is_some());

    driven.press(Key::Escape);
    driven.frame(&[]);

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.held("steps"), "0");
    assert!(driven.finds("Not a whole number").is_none());
}

#[test]
fn what_a_call_above_holds_cannot_be_changed() {
    let Some(mut driven) = Driven::standing_at_a_mark("stands-set-above", WHERE_IT_CALLS) else {
        return;
    };

    driven.press(Key::F11);
    driven.asks_of("each_frame: scripts/cart.rhai", Action::Focus);
    driven.asks_of(THE_CALLS, Action::Focus);
    driven.press(Key::ArrowDown);
    driven.frame(&[]);

    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_CALLS))
    );

    driven.asks_of(WHAT_IS_HELD, Action::Focus);
    driven.press(Key::Home);
    driven.press(Key::Enter);

    let told = driven.reads();

    assert!(
        !labels(&told)
            .iter()
            .any(|said| said.starts_with(TYPED_ANEW))
    );
    assert!(!driven.stands_on().starts_with(TYPED_ANEW));
}

#[test]
fn every_mark_is_listed_in_order_and_opened_or_let_go_by_pointer_and_by_keys() {
    let Some(mut driven) = Driven::marked_in_both_and_closed("marks-listed") else {
        return;
    };

    driven.opens_the_list_of_marks();

    let told = driven.told();
    let mut listed: Vec<&String> = told
        .iter()
        .filter(|said| said.starts_with("scripts/"))
        .collect();

    listed.sort();
    listed.dedup();

    assert_eq!(
        listed,
        [
            "scripts/cart.rhai:5: steps += 1;",
            "scripts/cart.rhai:7: me.place = #{ at: vec(far, 0, 0) };",
            "scripts/helps.rhai:2: let whole = by * 2;",
        ]
    );

    let row = driven.finds("scripts/cart.rhai:7").expect("the row");

    driven.click(row);
    driven.frame(&[]);

    assert!(driven.front_is(CART));
    assert_eq!(driven.marked_lines(), [WHERE_IT_COUNTS, WHERE_IT_IS_PUT]);

    driven.asks_of(ALL_THE_MARKS, Action::Focus);
    driven.press(Key::End);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert!(driven.front_is(HELPS));

    driven.asks_of(ALL_THE_MARKS, Action::Focus);
    driven.press(Key::Home);
    driven.press(Key::Delete);
    driven.frame(&[]);

    assert_eq!(
        driven.marks_of_every_script(),
        [
            ("helps.rhai".to_owned(), 2),
            ("cart.rhai".to_owned(), WHERE_IT_IS_PUT)
        ]
    );

    let told = driven.reads();
    let (_, row) = one_that_starts(&told, "scripts/helps.rhai:2");
    let bounds = row.bounds().expect("where the row is");
    let cross = egui::pos2(
        bounds.x1 as f32 - 8.0,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );

    driven.click(cross);
    driven.frame(&[]);

    assert_eq!(
        driven.marks_of_every_script(),
        [("cart.rhai".to_owned(), WHERE_IT_IS_PUT)]
    );

    driven.editor.bench.asks.push(Ask::LetsAllMarksGo);
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.marks_of_every_script().is_empty());
    assert!(driven.finds(&format!("{THE_MARKS} (0)")).is_none());
}

#[test]
fn a_mark_whose_file_is_gone_or_whose_line_runs_nothing_is_said_so() {
    let Some(mut driven) = Driven::marked_in_both_and_closed("marks-lacking") else {
        return;
    };

    fs::remove_file(driven.folder.join(HELPS)).expect("a file gone");
    fs::write(
        driven.folder.join(CART),
        GOES.replace("    steps += 1;\n", "\n"),
    )
    .expect("a script");
    driven.editor.bench.scripts.closes_all();
    driven.editor.opens_a_script(CART).expect("a script");
    driven
        .editor
        .bench
        .scripts
        .closes(&driven.folder.join(CART));
    driven
        .editor
        .opens_a_script("scripts/cart.rhai")
        .expect("a script");
    driven.frame(&[]);
    driven.opens_the_list_of_marks();
    driven.waits_for(|driven| {
        driven
            .editor
            .bench
            .scripts
            .listing
            .each
            .iter()
            .filter(|mark| mark.lacks.is_some())
            .count()
            == 2
    });

    let told = driven.told();

    assert!(
        told.iter()
            .any(|said| said.ends_with("nothing runs on the line")),
        "{told:?}"
    );
    assert!(
        told.iter().any(|said| said.ends_with("the file is gone")),
        "{told:?}"
    );
}

#[test]
fn a_mark_stops_in_a_script_the_scene_names_with_a_dot_in_front() {
    let Some(mut driven) = Driven::with("stands-dotted", |folder| {
        fs::create_dir_all(folder.join("scripts")).expect("a folder");
        fs::write(
            folder.join("scene.toml"),
            SCENE.replace("\"scripts/", "\"./scripts/"),
        )
        .expect("a scene");
        fs::write(folder.join(CART), GOES).expect("a script");
        fs::write(folder.join(HELPS), HELPS_IT).expect("a script");
    }) else {
        return;
    };

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.marks_line(WHERE_IT_COUNTS);
    driven.plays_until_it_stands();

    assert_eq!(
        driven.stood_at(),
        Some(("each_frame".to_owned(), WHERE_IT_COUNTS))
    );
}
