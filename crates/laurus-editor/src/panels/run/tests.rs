use std::time::Duration;

use egui::{
    Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, Node, NodeId, TreeId, TreeUpdate},
    pos2, vec2,
};
use laurus_fuzz::Scratch;
use laurus_runtime::{Folders, WhyNoRun};
use tracing::Level;

use super::{Strip, TIME_KEPT};
use crate::{
    aloud::is_read_from_now,
    bench::{Ask, Bench},
    commands::{BACK_TO_THE_RUN, Command, STEP_BACK, STEP_ON},
    log::Messages,
    look,
    looking_back::{LookingBack, RunKept, Whither, tests::a_run},
    panels::messages::Told,
};

const SIZE: egui::Vec2 = vec2(900.0, 600.0);
const LAST: Duration = Duration::from_secs(120);
const EARLIER: Duration = Duration::from_secs(50);
const STRAYED: &str =
    "Not quite what was played, since 0:41.00: crate stands 0.30 m from where it was";

struct Shown {
    _scratch: Scratch,
    context: Context,
    strip: Strip,
    bench: Bench,
    told: Option<TreeUpdate>,
    time: f64,
}

impl Shown {
    fn of(kept: Result<RunKept, WhyNoRun>) -> Self {
        let scratch = Scratch::named("laurus-editor-run");
        let folder = scratch.folder();
        let folders = Folders {
            sources: folder.to_path_buf(),
            library: folder.to_path_buf(),
            settings: folder.to_path_buf(),
            saves: folder.to_path_buf(),
            upscalers: folder.to_path_buf(),
            packs: folder.to_path_buf(),
        };
        let mut bench = Bench::new(Messages::default(), folders);

        bench.begins_to_play();
        bench.is_held = true;
        bench.looking_back = LookingBack::stands_on(kept);

        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);

        let mut shown = Self {
            _scratch: scratch,
            context,
            strip: Strip::default(),
            bench,
            told: None,
            time: 0.0,
        };

        shown.settles();
        shown
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.1;

        let whole = Rect::from_min_size(Pos2::ZERO, SIZE);
        let input = RawInput {
            screen_rect: Some(whole),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let Self {
            context,
            strip,
            bench,
            ..
        } = self;

        let mut output = context.run_ui(input, |ui| strip.show(ui, bench, whole.shrink(8.0)));

        output.textures_delta.clear();

        if let Some(told) = output.platform_output.accesskit_update.take() {
            self.told = Some(told);
        }
    }

    fn settles(&mut self) {
        for _ in 0..4 {
            self.frame(Vec::new());
        }
    }

    fn nodes(&self) -> impl Iterator<Item = &(NodeId, Node)> {
        self.told.iter().flat_map(|told| &told.nodes)
    }

    fn says(&self, said: &str) -> bool {
        self.nodes()
            .filter_map(|(_, node)| node.label().or(node.value()))
            .any(|label| label.contains(said))
    }

    fn named(&self, said: &str) -> (NodeId, Rect) {
        self.nodes()
            .find(|(_, node)| node.label().is_some_and(|label| label.starts_with(said)))
            .map(|(id, node)| {
                let bounds = node.bounds().expect("it has a place");
                let corner = |x: f64, y: f64| pos2(x as f32, y as f32);

                (
                    *id,
                    Rect::from_min_max(corner(bounds.x0, bounds.y0), corner(bounds.x1, bounds.y1)),
                )
            })
            .unwrap_or_else(|| panic!("nothing is called {said}"))
    }

    fn acts(&mut self, said: &str, action: Action) {
        let (target_node, _) = self.named(said);

        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        })]);
    }

    fn presses(&mut self, modifiers: Modifiers, key: Key) {
        self.frame(vec![Event::ModifiersChanged(modifiers)]);

        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }

    fn takes_the_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.bench.asks)
    }
}

#[test]
fn the_strip_says_the_moment_and_lies_at_the_foot_of_the_view() {
    let shown = Shown::of(Ok(a_run(LAST)));
    let (_, track) = shown.named(TIME_KEPT);

    assert!(shown.says("2:00.00 of 2:00.00, where the game stands"));
    assert!(track.width() > SIZE.x * 0.8, "{track}");
    assert!(track.top() > SIZE.y * 0.7, "{track}");
    assert!(track.bottom() < SIZE.y, "{track}");
}

#[test]
fn nothing_is_shown_where_no_run_is_kept_and_a_joiner_is_told_why() {
    let not_kept = Shown::of(Err(WhyNoRun::IsNotKept));
    let of_a_joiner = Shown::of(Err(WhyNoRun::IsOfWhoJoined));

    assert!(!not_kept.says(TIME_KEPT));
    assert!(!of_a_joiner.says(TIME_KEPT));
    assert!(of_a_joiner.says("whoever joined"));
}

#[test]
fn every_way_through_the_run_is_gone_by_keys_once_the_strip_has_them() {
    let mut shown = Shown::of(Ok(a_run(EARLIER)));

    shown.acts(TIME_KEPT, Action::Focus);
    shown.settles();
    shown.takes_the_asks();

    for (held, key, asked) in [
        (Modifiers::NONE, Key::ArrowLeft, Whither::AStepBack),
        (Modifiers::NONE, Key::ArrowRight, Whither::AStepOn),
        (Modifiers::SHIFT, Key::ArrowLeft, Whither::AFrameBack),
        (Modifiers::SHIFT, Key::ArrowRight, Whither::AFrameOn),
        (Modifiers::NONE, Key::PageUp, Whither::ToTheLastThatHappened),
        (
            Modifiers::NONE,
            Key::PageDown,
            Whither::ToTheNextThatHappened,
        ),
        (Modifiers::NONE, Key::Home, Whither::ToTheBeginning),
        (Modifiers::NONE, Key::End, Whither::ToTheRun),
    ] {
        shown.presses(held, key);

        assert_eq!(shown.takes_the_asks(), [Ask::LookBack(asked)], "{key:?}");
    }
}

#[test]
fn dragging_along_the_strip_asks_for_the_moment_under_the_pointer() {
    let mut shown = Shown::of(Ok(a_run(LAST)));

    let (_, track) = shown.named(TIME_KEPT);

    let at = |share: f32| pos2(track.left() + track.width() * share, track.center().y);
    let pressed = |at, pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };

    shown.frame(vec![Event::PointerMoved(at(0.8))]);
    shown.frame(vec![pressed(at(0.8), true)]);
    shown.frame(vec![Event::PointerMoved(at(0.4))]);

    let asked = shown.takes_the_asks();

    shown.frame(vec![pressed(at(0.4), false)]);

    let moments: Vec<f64> = asked
        .iter()
        .map(|ask| match ask {
            Ask::LookBack(Whither::At(at)) => at.as_secs_f64(),
            _ => panic!("{ask:?}"),
        })
        .collect();

    assert!((moments.first().expect("a press asks") - 100.0).abs() < 2.0);
    assert!((moments.last().expect("a drag asks") - 60.0).abs() < 2.0);
}

#[test]
fn the_buttons_ask_for_what_they_say_and_only_where_it_can_be() {
    let is_possible = |shown: &Shown, command: Command| command.is_possible(&shown.bench);
    let at_the_run = Shown::of(Ok(a_run(LAST)));
    let not_kept = Shown::of(Err(WhyNoRun::IsNotKept));
    let mut earlier = Shown::of(Ok(a_run(EARLIER)));

    assert!(is_possible(&at_the_run, STEP_BACK));
    assert!(!is_possible(&at_the_run, STEP_ON));
    assert!(!is_possible(&at_the_run, BACK_TO_THE_RUN));
    assert!(!is_possible(&not_kept, STEP_BACK));
    assert!(is_possible(&earlier, STEP_ON));

    earlier.acts(STEP_BACK.said, Action::Click);
    earlier.acts("Back to the run", Action::Click);

    assert_eq!(
        earlier.takes_the_asks(),
        [Whither::AStepBack, Whither::ToTheRun].map(Ask::LookBack)
    );
}

#[test]
fn a_stray_is_shown_said_and_told_once_among_the_messages() {
    let mut shown = Shown::of(Ok(RunKept {
        strayed: Some(STRAYED.to_owned()),
        ..a_run(EARLIER)
    }));

    shown.settles();

    let last = shown.bench.messages.last().expect("a message");

    assert!(shown.says(STRAYED));
    assert_eq!((last.level, last.times), (Level::WARN, 1));
    assert_eq!(last.said, STRAYED);
}

#[test]
fn trying_to_change_something_at_an_earlier_moment_says_why_it_cannot_be() {
    let at_the_run = Shown::of(Ok(a_run(LAST)));
    let mut earlier = Shown::of(Ok(a_run(EARLIER)));

    assert!(!at_the_run.bench.refuses_at_an_earlier_moment());

    earlier.bench.delete_the_chosen();

    let last = earlier.bench.messages.last().expect("a message");

    assert!(last.said.contains("earlier moment"), "{}", last.said);
}

#[test]
fn what_was_said_after_the_moment_shown_is_left_out_of_the_messages() {
    let mut shown = Shown::of(Ok(a_run(EARLIER)));
    let messages = Messages::default();
    let mut told = Told::default();

    for (at, said) in [
        (None, "the scene is opened"),
        (Some(49), "the door creaks"),
        (Some(51), "the door slams"),
    ] {
        messages.is_at(at.map(Duration::from_secs));
        messages.say(Level::INFO, said.to_owned());
    }

    let mut says = |until| {
        for _ in 0..3 {
            let mut output = shown.context.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                    ..RawInput::default()
                },
                |ui| told.show(ui, &messages, until, &mut Vec::new()),
            );

            output.textures_delta.clear();
            shown.told = output
                .platform_output
                .accesskit_update
                .take()
                .or(shown.told.take());
        }

        ["scene is opened", "creaks", "slams", "1 later message"].map(|said| shown.says(said))
    };

    assert_eq!(says(None), [true, true, true, false]);
    assert_eq!(says(Some(EARLIER)), [true, true, false, true]);
}
