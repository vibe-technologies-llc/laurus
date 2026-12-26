use egui::{Align2, Color32, Context, Frame, Id, Modal, ModalResponse, Ui, vec2};

use crate::look;

const WIDEST: f32 = 420.0;
const HIGHEST: f32 = 420.0;
const BELOW_THE_BAR: f32 = look::BAR + look::PAD;

pub struct Room {
    pub high: f32,
}

pub fn over_the_bar<Shown>(
    context: &Context,
    name: &str,
    shows: impl FnOnce(&mut Ui, Room) -> Shown,
) -> ModalResponse<Shown> {
    let id = Id::unique(name);
    let within = context.content_rect();
    let width = (within.width() - 2.0 * look::INDENT).clamp(0.0, WIDEST);
    let high = (within.height() - BELOW_THE_BAR - look::STATUS - 3.0 * look::BAR)
        .clamp(3.0 * look::ROW, HIGHEST);
    let area = Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, BELOW_THE_BAR));

    Modal::new(id)
        .area(area)
        .frame(Frame::window(&context.global_style()).inner_margin(look::PAD))
        .backdrop_color(Color32::from_black_alpha(96))
        .show(context, |ui| {
            ui.set_width(width);
            ui.label(look::title(name));
            ui.add_space(look::SMALL);
            shows(ui, Room { high })
        })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::ops::{Deref, DerefMut};

    use egui::{
        Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Ui,
        accesskit::{Node, NodeId, TreeUpdate},
        vec2,
    };
    use laurus_fuzz::Scratch;
    use laurus_runtime::Folders;

    use crate::{aloud::is_read_from_now, bench::Bench, log::Messages, look};

    pub const SCENE: &str =
        "laurus = \"scene\"\nversion = 1\n\n[entities.post]\nplace.at = [1.0, 0.0, 0.0]\n";

    pub struct BenchIn {
        bench: Bench,
        _scratch: Scratch,
    }

    impl Deref for BenchIn {
        type Target = Bench;

        fn deref(&self) -> &Bench {
            &self.bench
        }
    }

    impl DerefMut for BenchIn {
        fn deref_mut(&mut self) -> &mut Bench {
            &mut self.bench
        }
    }

    pub fn a_bench(named: &str) -> BenchIn {
        let scratch = Scratch::named(&format!("laurus-editor-bench-{named}"));
        let folder = scratch.folder();
        let folders = Folders {
            sources: folder.to_path_buf(),
            library: folder.to_path_buf(),
            settings: folder.to_path_buf(),
            saves: folder.to_path_buf(),
            upscalers: folder.to_path_buf(),
            packs: folder.join("packs"),
        };

        BenchIn {
            bench: Bench::new(Messages::default(), folders),
            _scratch: scratch,
        }
    }

    pub struct Screen {
        context: Context,
        told: Option<TreeUpdate>,
        time: f64,
    }

    impl Screen {
        pub fn new() -> Self {
            let context = Context::default();

            look::dressed(&context);
            is_read_from_now(&context, true);

            Self {
                context,
                told: None,
                time: 0.0,
            }
        }

        pub fn frame(&mut self, events: Vec<Event>, shows: impl FnMut(&mut Ui)) {
            self.time += 0.5;

            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))),
                time: Some(self.time),
                focused: true,
                events,
                ..RawInput::default()
            };
            let mut output = self.context.run_ui(input, shows);

            output.textures_delta.clear();

            if let Some(told) = output.platform_output.accesskit_update.take() {
                self.told = Some(told);
            }
        }

        pub fn settles(&mut self, mut shows: impl FnMut(&mut Ui)) {
            for _ in 0..3 {
                self.frame(Vec::new(), &mut shows);
            }
        }

        pub fn presses(&mut self, modifiers: Modifiers, key: Key, mut shows: impl FnMut(&mut Ui)) {
            for pressed in [true, false] {
                self.frame(
                    vec![Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    }],
                    &mut shows,
                );
            }

            self.settles(shows);
        }

        fn nodes(&self) -> impl Iterator<Item = &(NodeId, Node)> {
            self.told.iter().flat_map(|told| &told.nodes)
        }

        pub fn labels(&self) -> Vec<&str> {
            self.nodes()
                .filter_map(|(_, node)| node.label().or(node.value()))
                .collect()
        }
    }
}
