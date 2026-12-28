mod everywhere;
mod marked;
mod marking;
mod standing;

use std::{
    collections::BTreeSet,
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

use egui::{
    Align, Align2, Area, Color32, FontId, Frame, Id, Key, Label, Margin, Modifiers, Order, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, TextBuffer, TextEdit, Ui, UiBuilder, Vec2,
    style::ScrollAnimation,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    text_edit::TextEditState,
    vec2,
};
use laurus_runtime::SharedValues;
use laurus_script::{
    Scripting, Token, Verb, is_a_letter_of_a_name,
    offered::{Hint, Offer, Offers, hint_at, offered},
    reading::{Lexed, Read},
};
use tracing::Level;

#[cfg(test)]
mod tests;

use self::{
    everywhere::Everywhere,
    marked::Every,
    marking::{Lines, Marking},
    standing::Standing,
};
#[cfg(test)]
pub use self::{
    marked::{ALL_THE_MARKS, THE_MARKS},
    marking::WHAT_IT_ASKS_FIRST,
    standing::{THE_CALLS, TYPED_ANEW, WHAT_IS_HELD},
};
use crate::{
    bench::{Ask, Bench},
    files::Kind,
    glyph::Icon,
    look::{self, Marked, ROW},
    scripts::{
        Scripts,
        brackets::{self, Beside},
        checking::Desk,
        elsewhere::Unreadable,
        finding::Words,
        lines,
        marks::{Marked as MarkedAt, Marks},
        reach::Reached,
        slang::{self, names},
        tab::{Flaw, Tab},
        told::{
            Entry, Goes, Told, goes_from, of_a_handle, of_a_hook, of_a_part, of_verbs, told_at,
        },
        tongue::Tongue,
    },
    testing::Testing,
};

const UNREACHED_DOT: f32 = 2.0;
const MOST_FAULTS_SHOWN: usize = 4;
const SHARE_OF_WHERE_IT_STANDS: f32 = 0.42;
const HIGH_OF_A_HEAD: f32 = look::CONTROL + look::SMALL * 2.0;
const SHARE_OF_THE_REFERENCE: f32 = 0.38;
const SHARE_ABOVE_THE_REFERENCE: f32 = 0.55;
const NARROWEST_FOR_BOTH_ACROSS: f32 = 520.0;
const NARROWEST_REFERENCE: f32 = 200.0;
const WIDEST_REFERENCE: f32 = 440.0;
const WIDEST_TAB: f32 = 180.0;
const WIDEST_FLOAT: f32 = 440.0;
const ROWS_OFFERED: usize = 10;
const LINES_SEEN_AROUND: f32 = 2.0;
const MOST_FOUND: usize = 1000;
const WHERE: f32 = 64.0;
const INDENT: &str = "    ";
const MOST_ELSEWHERE_SHOWN: usize = 4;
pub const ELSEWHERE: &str = "Scripts that do not read";
pub const GOES_TO_A_LINE: &str = "Go to line";
const A_LINE_AND_A_COLUMN: &str = "line, or line:column";
const SHARE_OF_WHAT_IS_SEARCHED: f32 = 0.5;
pub const REPLACES_WITH: &str = "Replace with";
pub const REPLACES: &str = "Replace";
pub const REPLACES_ALL: &str = "Replace all";
pub const MATCHES_CASE: &str = "Match case";
pub const TAKES_WHOLE_WORDS: &str = "Whole word";
const UNSAVED: &str = " •";
pub const THE_REFERENCE: &str = "Reference";
pub const COPIES_A_SCRIPT: &str = "Copy into the project";
pub const CLOSES_A_SCRIPT: &str = "Close the script";

#[derive(Default)]
pub struct Writing {
    words: Words,
    with: String,
    finds: bool,
    replaces: bool,
    focuses_the_search: bool,
    focuses_the_replacement: bool,
    everywhere: Everywhere,
    says: Option<String>,
    looked_up: String,
    marked: Option<Entry>,
    lexed: Lately,
    marking: Marking,
    standing: Standing,
    every: Every,
    nothing_runs_at: Option<usize>,
    goes_to_line: Option<String>,
    focuses_the_line: bool,
    caret_was: usize,
}

#[derive(Default)]
struct Pressed {
    up: usize,
    down: usize,
    takes: bool,
    closes: bool,
    undoes: bool,
    redoes: bool,
    goes: bool,
    finds: bool,
    replaces: bool,
    indents: bool,
    breaks: bool,
    asks_a_line: bool,
    matches: bool,
}

impl Pressed {
    fn only_read(self) -> Self {
        Self {
            goes: self.goes,
            finds: self.finds,
            asks_a_line: self.asks_a_line,
            matches: self.matches,
            ..Self::default()
        }
    }
}

struct ScrollsTo {
    at: usize,
    align: Option<Align>,
}

struct Laid {
    galley: Arc<egui::Galley>,
    at: Pos2,
    response: egui::Response,
    marks: Option<usize>,
}

fn line_of(text: &str, byte: usize) -> usize {
    text[..text.floor_char_boundary(byte)].matches('\n').count() + 1
}

fn lines_in(galley: &egui::Galley, at: Pos2, margin: Rect) -> Lines {
    let mut each: Vec<(usize, Rect)> = Vec::new();
    let mut goes_on = false;

    for row in &galley.rows {
        let rect = row.rect().translate(at.to_vec2());

        match each.last_mut().filter(|_| goes_on) {
            Some((_, whole)) => *whole = whole.union(rect),
            None => each.push((each.len() + 1, rect)),
        }

        goes_on = !row.ends_with_newline;
    }

    Lines {
        each,
        margin,
        a_row: galley.rows.first().map_or(ROW, |row| row.height()),
    }
}

fn chars_before(text: &str, byte: usize) -> usize {
    text[..text.floor_char_boundary(byte)].chars().count()
}

fn byte_at(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(at, _)| at)
}

fn chosen_in(context: &egui::Context, id: Id, text: &str) -> Range<usize> {
    TextEditState::load(context, id)
        .and_then(|state| state.cursor.char_range())
        .map_or(0..0, |range| {
            let [from, to] = [range.secondary.index.0, range.primary.index.0];

            byte_at(text, from.min(to))..byte_at(text, from.max(to))
        })
}

fn caret_in(context: &egui::Context, id: Id, text: &str) -> usize {
    TextEditState::load(context, id)
        .and_then(|state| state.cursor.char_range())
        .map_or(0, |range| byte_at(text, range.primary.index.0))
}

fn choose(context: &egui::Context, id: Id, text: &str, span: &Range<usize>) {
    puts_the_caret(context, id, text, span);
    context.memory_mut(|memory| memory.request_focus(id));
}

fn puts_the_caret(context: &egui::Context, id: Id, text: &str, span: &Range<usize>) {
    let mut state = TextEditState::load(context, id).unwrap_or_default();

    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(chars_before(text, span.start)),
        CCursor::new(chars_before(text, span.end)),
    )));
    state.store(context, id);
}

fn pressed(ui: &Ui, completes: bool) -> Pressed {
    ui.input_mut(|input| {
        let mut pressed = Pressed::default();
        let control = Modifiers::COMMAND;

        if completes {
            while input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                pressed.down += 1;
            }

            while input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                pressed.up += 1;
            }

            pressed.takes = input.consume_key(Modifiers::NONE, Key::Enter)
                | input.consume_key(Modifiers::NONE, Key::Tab);
            pressed.closes = input.consume_key(Modifiers::NONE, Key::Escape);
        } else {
            pressed.indents = input.consume_key(Modifiers::NONE, Key::Tab);
            pressed.breaks = input.consume_key(Modifiers::NONE, Key::Enter);
        }

        pressed.redoes = input.consume_key(control.plus(Modifiers::SHIFT), Key::Z)
            | input.consume_key(control, Key::Y);
        pressed.undoes = input.consume_key(control, Key::Z);
        pressed.goes = input.consume_key(Modifiers::NONE, Key::F12);
        pressed.finds = input.consume_key(control, Key::F);
        pressed.replaces = input.consume_key(control, Key::H);
        pressed.asks_a_line = input.consume_key(control, Key::G);
        pressed.matches = [Key::Backslash, Key::Pipe]
            .into_iter()
            .any(|key| input.consume_key(control.plus(Modifiers::SHIFT), key));

        pressed
    })
}

fn is_escaped(ui: &mut Ui, field: &egui::Response) -> bool {
    (field.has_focus() || field.lost_focus())
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
}

fn toggles(ui: &mut Ui, words: &mut Words) {
    for (is_on, said) in [
        (&mut words.matches_case, MATCHES_CASE),
        (&mut words.whole_word, TAKES_WHOLE_WORDS),
    ] {
        if look::toggle(ui, *is_on, said).clicked() {
            *is_on = !*is_on;
        }
    }
}

fn replacement_field(ui: &mut Ui, with: &mut String, width: f32) -> egui::Response {
    let within = Margin::symmetric(look::SMALL as i8, look::TIGHT as i8);

    ui.add(
        look::field(with)
            .hint_text(REPLACES_WITH)
            .margin(within)
            .desired_width((width - within.sum().x).max(0.0)),
    )
    .accessible_name(REPLACES_WITH)
}

pub fn coloured(
    text: &str,
    tokens: &[Token],
    faults: &[Range<usize>],
    (found, paired): (&[Range<usize>], &[Range<usize>]),
    (wrap, line): (f32, f32),
) -> LayoutJob {
    let mut cuts = vec![0, text.len()];

    for span in tokens
        .iter()
        .map(|token| &token.span)
        .chain(faults)
        .chain(found)
        .chain(paired)
    {
        cuts.extend([span.start, span.end]);
    }

    cuts.retain(|cut| *cut <= text.len() && text.is_char_boundary(*cut));
    cuts.sort_unstable();
    cuts.dedup();

    let mut job = LayoutJob::default();
    let mut next = 0;

    job.wrap.max_width = wrap;

    for pair in cuts.windows(2) {
        let [from, to] = [pair[0], pair[1]];

        while tokens.get(next).is_some_and(|token| token.span.end <= from) {
            next += 1;
        }

        let sort = tokens
            .get(next)
            .filter(|token| token.span.start <= from)
            .map(|token| token.sort);
        let meets =
            |spans: &[Range<usize>]| spans.iter().any(|span| span.start < to && from < span.end);

        job.append(
            &text[from..to],
            0.0,
            TextFormat {
                font_id: look::code(look::BODY),
                color: sort.map_or(look::TEXT, look::of_code),
                underline: if meets(faults) {
                    Stroke::new(line, look::WRONG)
                } else {
                    Stroke::NONE
                },
                background: if meets(paired) {
                    look::PRESSED
                } else if meets(found) {
                    look::HOVERED
                } else {
                    Color32::TRANSPARENT
                },
                ..TextFormat::default()
            },
        );
    }

    job
}

#[derive(Clone, Copy)]
struct Reads<'a> {
    scripting: &'a Scripting,
    reached: &'a Reached,
    shared: &'a SharedValues,
    unreached: &'a BTreeSet<usize>,
    tongue: Tongue,
}

type Lately = Option<((Tongue, usize), String, Arc<Lexed>)>;

impl<'a> Reads<'a> {
    fn lexed(&self, cached: &mut Lately, text: &str) -> Arc<Lexed> {
        let read_as = (self.tongue, self.scripting.verbs.len());

        match cached {
            Some((as_it_was, of, lexed)) if *as_it_was == read_as && of == text => lexed.clone(),

            _ => {
                let lexed = Arc::new(match self.tongue {
                    Tongue::Rhai => Lexed::of(self.scripting, text),
                    Tongue::Slang => Lexed::of_tokens(slang::tokens_in(text)),
                });

                *cached = Some((read_as, text.to_owned(), lexed.clone()));
                lexed
            }
        }
    }

    fn read<'b>(&self, text: &'b str, lexed: &'b Lexed) -> Read<'b>
    where
        'a: 'b,
    {
        Read::of(self.scripting, text, lexed, &self.reached.functions)
    }

    fn offers(&self, text: &str, lexed: &Lexed, caret: usize) -> Offers {
        match self.tongue {
            Tongue::Rhai => offered(&self.read(text, lexed), caret),
            Tongue::Slang => slang::offered(text, &lexed.all, caret, self.shared),
        }
    }

    fn hints(&self, text: &str, lexed: &Lexed, caret: usize) -> Option<Hint> {
        match self.tongue {
            Tongue::Rhai => hint_at(&self.read(text, lexed), caret),
            Tongue::Slang => names::hint_at(text, &lexed.all, caret, &self.reached.imported),
        }
    }

    fn tells(&self, text: &str, lexed: &Lexed, at: usize) -> Option<(Range<usize>, Told)> {
        match self.tongue {
            Tongue::Rhai => told_at(&self.read(text, lexed), at),
            Tongue::Slang => slang::told_at(text, &lexed.all, at),
        }
    }

    fn goes(&self, text: &str, lexed: &Lexed, at: usize) -> Option<Goes> {
        match self.tongue {
            Tongue::Rhai => goes_from(&self.read(text, lexed), at),
            Tongue::Slang => names::goes_from(text, &lexed.all, at, &self.reached.imported),
        }
    }
}

fn code_of(ui: &mut Ui, (scripting, tongue): (&Scripting, Tongue), text: &str) {
    let tokens = match tongue {
        Tongue::Rhai => scripting.tokens_of(text),
        Tongue::Slang => slang::tokens_in(text),
    };
    let job = coloured(
        text,
        &tokens,
        &[],
        (&[], &[]),
        (ui.available_width(), look::hair(ui.ctx())),
    );

    ui.add(Label::new(job).wrap());
}

fn told(ui: &mut Ui, by: (&Scripting, Tongue), told: &Told) {
    ui.set_max_width(WIDEST_FLOAT);
    ui.spacing_mut().item_spacing.y = look::SMALL;

    for written in &told.written {
        code_of(ui, by, written);
    }

    ui.add(Label::new(RichText::new(&told.says).color(look::TEXT)).wrap());

    for takes in &told.takes {
        ui.add(Label::new(RichText::new(format!("takes {takes}")).color(look::QUIET)).wrap());
    }

    if let Some(gives) = &told.gives {
        ui.add(Label::new(RichText::new(format!("gives {gives}")).color(look::QUIET)).wrap());
    }

    if !told.example.is_empty() {
        ui.add_space(look::SMALL);
        code_of(ui, by, &told.example);
    }
}

impl Tab {
    fn replaces(&mut self, span: Range<usize>, with: &str, caret: usize, now: f64) -> usize {
        let before = self.text.clone();

        self.text.replace_range(span.clone(), with);
        self.changed_from(before, caret, now, false);

        span.start
    }
}

fn indent_of_the_line(text: &str, caret: usize) -> String {
    let begins = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let line = &text[begins..caret];
    let indent: String = line.chars().take_while(|letter| *letter == ' ').collect();

    if line.trim_end().ends_with(['{', '(', '[']) {
        format!("{indent}{INDENT}")
    } else {
        indent
    }
}

fn parted_for_the_reference(whole: Rect, is_shown: bool, hair: f32) -> [Rect; 3] {
    if !is_shown {
        return [whole, Rect::NOTHING, Rect::NOTHING];
    }

    if whole.width() < NARROWEST_FOR_BOTH_ACROSS {
        let writes_in = whole.with_max_y(whole.top() + whole.height() * SHARE_ABOVE_THE_REFERENCE);
        let looks_up_in = whole.with_min_y(writes_in.bottom() + hair);

        let between = whole
            .with_min_y(writes_in.bottom())
            .with_max_y(looks_up_in.top());

        return [writes_in, between, looks_up_in];
    }

    let reference =
        (whole.width() * SHARE_OF_THE_REFERENCE).clamp(NARROWEST_REFERENCE, WIDEST_REFERENCE);
    let writes_in = whole.with_max_x(whole.right() - reference);
    let looks_up_in = whole.with_min_x(writes_in.right() + hair);

    let between = whole
        .with_min_x(writes_in.right())
        .with_max_x(looks_up_in.left());

    [writes_in, between, looks_up_in]
}

impl Writing {
    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let now = ui.input(|input| input.time);
        let roots = bench.where_scripts_are();
        let desk = roots.clone().map(|roots| Desk {
            roots,
            library: bench.folders.library.clone(),
            shaders: bench
                .files
                .of(Kind::Shader)
                .map(|found| found.file.clone())
                .collect(),
            shared: bench.shared.clone(),
        });
        let scripts = &mut bench.scripts;

        scripts.surfaces_are_worked_out_at(desk);
        scripts.checks(now);
        scripts.gathers(roots.clone(), now);
        ui.spacing_mut().item_spacing.y = 0.0;

        if std::mem::take(&mut scripts.is_to_search_all) {
            let picked = scripts.front().map(|tab| {
                let id = Id::unique("script").with(tab.serial);

                tab.text[chosen_in(ui.ctx(), id, &tab.text)].to_owned()
            });

            self.everywhere.opens(picked.as_deref());
        }

        self.head(ui, scripts, &mut bench.asks);
        look::rule(ui);

        let all = ui.available_rect_before_wrap();
        let searches_in = match (self.everywhere.is_shown, scripts.tabs.is_empty()) {
            (false, _) => all.with_min_y(all.bottom()),
            (true, true) => all,

            (true, false) => {
                all.with_min_y(all.bottom() - all.height() * SHARE_OF_WHAT_IS_SEARCHED)
            }
        };

        scripts.lists_every_mark(roots.as_ref());

        let listed_in = all
            .with_max_y(searches_in.top())
            .with_min_y(searches_in.top() - self.every.high(scripts).min(all.height() * 0.5));
        let wrong: Vec<(PathBuf, Unreadable)> = scripts
            .elsewhere
            .all()
            .filter(|(path, _)| scripts.of(path).is_none())
            .map(|(path, wrong)| (path.clone(), wrong.clone()))
            .collect();
        let high_elsewhere = match wrong.len() {
            0 => 0.0,
            count => (count.min(MOST_ELSEWHERE_SHOWN) + 1) as f32 * ROW + look::hair(ui.ctx()),
        };

        let elsewhere_in = all
            .with_max_y(listed_in.top())
            .with_min_y(listed_in.top() - high_elsewhere.min(all.height() * 0.4));
        let whole = all.with_max_y(elsewhere_in.top());
        let [writes_in, between, looks_up_in] =
            parted_for_the_reference(whole, scripts.shows_the_reference, look::hair(ui.ctx()));

        ui.scope_builder(UiBuilder::new().max_rect(writes_in), |ui| {
            self.writes(ui, scripts, (&bench.testing, &mut bench.asks), now);
        });

        if let Some(line) = self.nothing_runs_at.take() {
            bench.messages.say(
                Level::INFO,
                format!("No line {line} or after it in its function runs, so none is stopped at"),
            );
        }

        if let Some(scripting) =
            scripts.scripting_for(scripts.front().map(|tab| tab.path.as_path()))
            && scripts.shows_the_reference
        {
            ui.painter().rect_filled(between, 0.0, look::UNDER_ALL);
            ui.scope_builder(UiBuilder::new().max_rect(looks_up_in), |ui| {
                ui.set_clip_rect(looks_up_in);
                self.reference(ui, scripts, &scripting);
            });
        }

        if elsewhere_in.height() > 0.0 {
            ui.scope_builder(UiBuilder::new().max_rect(elsewhere_in), |ui| {
                ui.set_clip_rect(elsewhere_in);
                look::rule(ui);
                unreadable_rows(ui, &wrong, &mut bench.asks);
            });
        }

        if listed_in.height() > 0.0 {
            ui.scope_builder(UiBuilder::new().max_rect(listed_in), |ui| {
                ui.set_clip_rect(listed_in);
                look::rule(ui);
                scripts.marks_are_worked_in = self.every.show(ui, scripts, &mut bench.asks);
            });
        }

        if let Some(said) = self.says.take() {
            bench.messages.say(Level::INFO, said);
        }

        if self.everywhere.is_shown {
            ui.scope_builder(UiBuilder::new().max_rect(searches_in), |ui| {
                ui.set_clip_rect(searches_in);
                look::rule(ui);
                self.everywhere.show(ui, bench);
            });
        }

        ui.allocate_rect(all, Sense::hover());
    }

    fn head(&self, ui: &mut Ui, scripts: &mut Scripts, asks: &mut Vec<Ask>) {
        look::head(ui, |ui| {
            let row = ui.available_rect_before_wrap();
            let said = ui.painter().layout_no_wrap(
                THE_REFERENCE.to_owned(),
                FontId::new(look::BODY, look::medium()),
                look::TEXT,
            );
            let toggle = said.size().x + look::PAD * 2.0;

            let tabs = row.with_max_x(row.right() - toggle - look::GAP);

            ui.scope_builder(
                UiBuilder::new().max_rect(row.with_min_x(row.right() - toggle)),
                |ui| {
                    if look::toggle(ui, scripts.shows_the_reference, THE_REFERENCE)
                        .on_hover_text(match scripts.front().map(|tab| tab.tongue) {
                            Some(Tongue::Slang) => "What the code of a surface can reach",
                            _ => "What a script can reach: hooks, verbs, handles and parts",
                        })
                        .clicked()
                    {
                        scripts.shows_the_reference = !scripts.shows_the_reference;
                    }
                },
            );

            let count = scripts.tabs.len().max(1) as f32;
            let width = ((tabs.width() - look::TIGHT * (count - 1.0)) / count).min(WIDEST_TAB);
            let mut left = tabs.left();

            for (at, tab) in scripts.tabs.iter().enumerate() {
                let rect = Rect::from_min_size(
                    egui::pos2(left, tabs.top()),
                    vec2(width.max(0.0), look::CONTROL),
                );
                let response = ui.interact(
                    rect,
                    Id::unique("script tab").with(tab.serial),
                    Sense::click(),
                );
                let is_front = at == scripts.front;

                let fill = match (is_front, response.hovered()) {
                    (true, _) => look::CHOSEN,
                    (false, true) => look::RAISED,
                    (false, false) => Color32::TRANSPARENT,
                };

                ui.painter().rect_filled(rect, look::ROUND, fill);

                let close = Rect::from_min_size(
                    egui::pos2(rect.right() - look::CONTROL, rect.top()),
                    Vec2::splat(look::CONTROL),
                );
                let words = rect
                    .with_min_x(rect.left() + look::PAD)
                    .with_max_x(close.left());
                let name = if tab.is_unsaved() {
                    format!("{}{UNSAVED}", tab.name())
                } else {
                    tab.name()
                };

                look::ring(ui, &response, rect);
                look::named(ui, &response, &name);
                look::name(
                    ui,
                    words,
                    &name,
                    if is_front { look::BRIGHT } else { look::QUIET },
                );

                let what_it_is = match &tab.pack {
                    Some(pack) => format!("Of the pack {pack}, and only read"),
                    None => "Ctrl+S saves it".to_owned(),
                };

                if response
                    .on_hover_text(format!("{}\n{what_it_is}", tab.path.display()))
                    .clicked()
                {
                    scripts.front = at;
                }

                ui.scope_builder(UiBuilder::new().max_rect(close), |ui| {
                    if look::icon_button(ui, Icon::Close, CLOSES_A_SCRIPT)
                        .on_hover_text(format!("Close {}", tab.name()))
                        .clicked()
                    {
                        asks.push(Ask::CloseScript(tab.path.clone()));
                    }
                });

                left = rect.right() + look::TIGHT;
            }
        });
    }

    fn writes(
        &mut self,
        ui: &mut Ui,
        scripts: &mut Scripts,
        (testing, asks): (&Testing, &mut Vec<Ask>),
        now: f64,
    ) {
        let Some(scripting) = scripts.scripting_for(scripts.front().map(|tab| tab.path.as_path()))
        else {
            look::nothing(
                ui,
                Icon::Script,
                "Scripts are read once a scene is open",
                "",
            );
            return;
        };
        let front = scripts.front;
        let reached = scripts.reached.clone();
        let shared = scripts.shared();
        let Scripts {
            tabs,
            is_typed_in,
            shows,
            shows_the_reference,
            marks_here,
            is_asked_what_first,
            is_typed_anew,
            stood,
            ..
        } = scripts;

        *is_asked_what_first = false;
        *is_typed_anew = false;

        if let Some(stood) = stood {
            Standing::head(ui, stood, asks);
        }

        let Some(tab) = tabs.get_mut(front) else {
            look::nothing(
                ui,
                Icon::Script,
                "No script open",
                "Open one from the Files pane, beside an entity's script or beside the code of a material",
            );
            return;
        };

        if self.finds {
            self.finding(ui, tab, now);
            look::rule(ui);
        }

        if self.goes_to_line.is_some() {
            self.asking_for_a_line(ui, tab);
            look::rule(ui);
        }

        if let Some(pack) = &tab.pack
            && of_a_pack(ui, pack)
        {
            asks.push(Ask::CopyScript(tab.path.clone()));
        }

        let shown = tab
            .flaws(&reached.lacking)
            .len()
            .clamp(1, MOST_FAULTS_SHOWN) as f32;
        let hair = look::hair(ui.ctx());
        let whole = ui.available_rect_before_wrap();

        let stands_in = match stood {
            Some(_) => whole.with_min_y(whole.bottom() - whole.height() * SHARE_OF_WHERE_IT_STANDS),
            None => whole.with_min_y(whole.bottom()),
        };
        let above = whole.with_max_y(stands_in.top());
        let faults_in = above.with_min_y(above.bottom() - shown * ROW - hair);

        let id = Id::unique("script").with(tab.serial);
        let caret_is_at = |context: &egui::Context, tab: &Tab| {
            let caret = tab
                .selects
                .as_ref()
                .map(|span| span.end)
                .or(tab.shows)
                .unwrap_or_else(|| caret_in(context, id, &tab.text));

            line_of(&tab.text, caret)
        };
        let line = caret_is_at(ui.ctx(), tab);

        if let Some(asked) = marks_here.take().filter(|_| tab.is_stopped_at()) {
            self.marks(ui.ctx(), tab, (asked, line));
        }

        let line = caret_is_at(ui.ctx(), tab);
        let asks_in = if tab.mark_at(line).is_some() {
            faults_in
                .with_max_y(faults_in.top())
                .with_min_y(faults_in.top() - HIGH_OF_A_HEAD - hair)
        } else {
            faults_in.with_max_y(faults_in.top())
        };
        let code_in = above.with_max_y(asks_in.top());

        let stands_at = stood.as_ref().and_then(|stood| {
            let level = stood.looked_at()?;

            (stood.place()? == tab.path)
                .then(|| tab.line_out_of_the_game(level.line))
                .flatten()
                .map(|line| (line, stood.level == 0))
        });

        let mut goes = None;

        ui.scope_builder(UiBuilder::new().max_rect(code_in), |ui| {
            ui.set_clip_rect(code_in);

            let unreached = testing.unreached(&tab.path, &tab.text);
            let by = Reads {
                unreached: &unreached,
                scripting: &scripting,
                reached: &reached,
                shared: &shared,
                tongue: tab.tongue,
            };

            *is_typed_in = self.code(ui, tab, by, stands_at, &mut goes, now);
        });

        ui.scope_builder(UiBuilder::new().max_rect(faults_in), |ui| {
            look::rule(ui);

            if let Some(span) = flaws(ui, tab, &reached) {
                tab.selects = Some(span);
            }
        });

        self.marking.says(ui, tab, line);
        self.marking.settles_what_was_left(tabs, (front, line));

        ui.scope_builder(UiBuilder::new().max_rect(asks_in), |ui| {
            ui.set_clip_rect(asks_in);
            look::rule(ui);
            *is_asked_what_first = self.marking.asks(ui, tabs, (front, line));
            *is_typed_in |= *is_asked_what_first;
        });

        if let Some(stood) = stood {
            ui.scope_builder(UiBuilder::new().max_rect(stands_in), |ui| {
                look::rule(ui);

                if let Some(said) = self.standing.show(ui, stood, asks) {
                    self.says = Some(said);
                }

                *is_typed_anew = self.standing.is_typed_anew();
            });
        }

        ui.allocate_rect(whole, Sense::hover());

        let Some(tab) = tabs.get_mut(front) else {
            return;
        };

        match goes {
            Some(Goes::Within(span)) => tab.selects = Some(span),

            Some(Goes::Into { path, name, takes }) => {
                asks.push(Ask::GoIntoScript { path, name, takes });
            }

            Some(Goes::At { path, span }) => {
                asks.push(Ask::GoIntoSlang { path, span });
            }

            Some(Goes::To(entry)) => {
                *shows_the_reference = true;
                *shows = Some(entry);
            }

            None => {}
        }
    }

    fn marks(&mut self, context: &egui::Context, tab: &mut Tab, (asked, line): (Marks, usize)) {
        match self.marking.heeds(tab, asked, line) {
            MarkedAt::Nowhere(line) => self.nothing_runs_at = Some(line),

            MarkedAt::At(runs_at) => {
                let begins = tab.begins_at(runs_at);
                let id = Id::unique("script").with(tab.serial);

                choose(context, id, &tab.text, &(begins..begins));
            }

            MarkedAt::NotAnyMore(_) => {}
        }
    }

    fn finding(&mut self, ui: &mut Ui, tab: &mut Tab, now: f64) {
        let found = self.words.found_in(&tab.text, MOST_FOUND);
        let id = Id::unique("script").with(tab.serial);
        let chosen = chosen_in(ui.ctx(), id, &tab.text);

        let at = found.iter().position(|span| *span == chosen);
        let replaces = self.replaces && tab.pack.is_none();

        let mut goes = None;
        let mut closes = false;

        look::head(ui, |ui| {
            let search = look::search(
                ui,
                &mut self.words.sought,
                (ui.available_width() * 0.4).max(look::CONTROL),
            )
            .accessible_name("Search");

            if std::mem::take(&mut self.focuses_the_search) {
                search.request_focus();
            }

            if search.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                goes = Some(!ui.input(|input| input.modifiers.shift));
                search.request_focus();
            }

            closes |= is_escaped(ui, &search);

            let said = match (at, found.len()) {
                (_, 0) if self.words.sought.is_empty() => String::new(),
                (_, 0) => "No matches".to_owned(),
                (Some(at), all) => format!("{} of {all}", at + 1),
                (None, all) => format!("{all} found"),
            };

            ui.label(RichText::new(said).color(look::DIM));
            toggles(ui, &mut self.words);

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                closes |= look::icon_button(ui, Icon::Close, "Close the search").clicked();

                if ui.button("Next").on_hover_text("Enter").clicked() {
                    goes = Some(true);
                }

                if ui.button("Previous").on_hover_text("Shift+Enter").clicked() {
                    goes = Some(false);
                }
            });
        });

        if replaces {
            let mut replaces_one = false;
            let mut replaces_all = false;

            look::head(ui, |ui| {
                let width = (ui.available_width() * 0.4).max(look::CONTROL);
                let field = replacement_field(ui, &mut self.with, width);

                if std::mem::take(&mut self.focuses_the_replacement) {
                    field.request_focus();
                }

                if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    replaces_one = true;
                    self.focuses_the_replacement = true;
                }

                closes |= is_escaped(ui, &field);
                replaces_one |= ui.button(REPLACES).on_hover_text("Enter").clicked();
                replaces_all |= ui.button(REPLACES_ALL).clicked();
            });

            if replaces_one {
                self.replaces_the_chosen(tab, chosen.clone(), now);
            }

            if replaces_all {
                self.replaces_all(tab, now);
            }
        }

        if closes {
            self.finds = false;
        }

        if let Some(forward) = goes
            && !found.is_empty()
        {
            let next = if forward {
                found
                    .iter()
                    .position(|span| span.start >= chosen.end.max(chosen.start + 1))
                    .unwrap_or(0)
            } else {
                found
                    .iter()
                    .rposition(|span| span.start < chosen.start)
                    .unwrap_or(found.len() - 1)
            };

            tab.selects = Some(found[next].clone());
            self.focuses_the_search = true;
        }
    }

    fn asking_for_a_line(&mut self, ui: &mut Ui, tab: &mut Tab) {
        let Some(typed) = &mut self.goes_to_line else {
            return;
        };
        let mut closes = false;
        let mut goes = None;

        look::head(ui, |ui| {
            ui.label(RichText::new(GOES_TO_A_LINE).color(look::DIM));

            let field = ui
                .add(
                    look::field(typed)
                        .hint_text(A_LINE_AND_A_COLUMN)
                        .desired_width(ui.available_width() * 0.4),
                )
                .accessible_name(GOES_TO_A_LINE);

            if std::mem::take(&mut self.focuses_the_line) {
                field.request_focus();
            }

            if field.lost_focus()
                && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
            {
                goes = lines::place_of(&tab.text, typed);
                closes = goes.is_some();

                if goes.is_none() {
                    field.request_focus();
                }
            }

            closes |= is_escaped(ui, &field);
        });

        if let Some(at) = goes {
            tab.selects = Some(at..at);
        }

        if closes {
            self.goes_to_line = None;
        }
    }

    fn replaces_the_chosen(&mut self, tab: &mut Tab, chosen: Range<usize>, now: f64) {
        let found = self.words.found_in(&tab.text, usize::MAX);

        if !found.contains(&chosen) {
            tab.selects = found
                .iter()
                .find(|span| span.start >= chosen.start)
                .or(found.first())
                .cloned();

            return;
        }

        let after = chosen.start + self.with.len();
        let caret = chosen.end;

        tab.replaces(chosen, &self.with, caret, now);
        tab.completing = None;

        let left = self.words.found_in(&tab.text, usize::MAX);

        tab.selects = Some(
            left.iter()
                .find(|span| span.start >= after)
                .or(left.first())
                .cloned()
                .unwrap_or(after..after),
        );
    }

    fn replaces_all(&mut self, tab: &mut Tab, now: f64) {
        let matches = tab.replaces_all(&self.words, &self.with, now);
        let said = if matches == 1 {
            "1 match".to_owned()
        } else {
            format!("{matches} matches")
        };

        self.says = Some(format!("Replaced {said} in {}", tab.name()));
    }

    fn code(
        &mut self,
        ui: &mut Ui,
        tab: &mut Tab,
        by: Reads<'_>,
        stands_at: Option<(usize, bool)>,
        goes: &mut Option<Goes>,
        now: f64,
    ) -> bool {
        let id = Id::unique("script").with(tab.serial);
        let context = ui.ctx().clone();

        let has_focus = context.memory(|memory| memory.has_focus(id));
        let pressed = match (has_focus, &tab.pack) {
            (true, None) => pressed(ui, tab.completing.is_some()),
            (true, Some(_)) => pressed(ui, false).only_read(),
            (false, _) => Pressed::default(),
        };

        let caret = caret_in(&context, id, &tab.text);
        let chosen = chosen_in(&context, id, &tab.text);

        self.does(tab, by, &pressed, (caret, chosen), now, goes);

        let shows = tab.shows.take().map(|at| {
            puts_the_caret(&context, id, &tab.text, &(at..at));

            ScrollsTo { at, align: None }
        });
        let selects = tab.selects.take().map(|span| {
            choose(&context, id, &tab.text, &span);

            ScrollsTo {
                at: span.start,
                align: Some(Align::Center),
            }
        });

        let scrolls_to = selects.or(shows);

        let before = tab.text.clone();
        let caret = caret_in(&context, id, &tab.text);
        let laid = self.laid_out(ui, tab, by, (id, scrolls_to), stands_at);

        if let Some(line) = laid.marks {
            self.marks(&context, tab, (Marks::OrNot, line));
        }

        if laid.response.changed() {
            let grows = tab.text.len() > before.len();

            tab.changed_from(before, caret, now, true);

            let caret = caret_in(&context, id, &tab.text);
            let typed = tab.text[..caret].chars().next_back();
            let is_a_word =
                typed.is_some_and(|letter| is_a_letter_of_a_name(letter) || letter == '.');

            if grows && is_a_word {
                tab.completing = Some(tab.completing.unwrap_or(0));
            } else if !is_a_word {
                tab.completing = None;
            }
        }

        let caret = caret_in(&context, id, &tab.text);
        let has_focus = laid.response.has_focus();

        if !has_focus {
            tab.completing = None;
        }

        let lexed = by.lexed(&mut self.lexed, &tab.text);
        let offers = if tab.completing.is_some() {
            by.offers(&tab.text, &lexed, caret)
        } else {
            Default::default()
        };

        if offers.offers.is_empty() {
            tab.completing = None;
        }

        if laid.response.clicked()
            && ui.input(|input| input.modifiers.command)
            && let Some(pointer) = laid.response.interact_pointer_pos()
        {
            let at = laid.galley.cursor_from_pos(pointer - laid.at);

            *goes = by.goes(&tab.text, &lexed, byte_at(&tab.text, at.index.0));
        }

        let caret_at = laid
            .galley
            .pos_from_cursor(CCursor::new(chars_before(&tab.text, caret)));
        let caret_at = caret_at.translate(laid.at.to_vec2());

        if has_focus {
            if let Some(hint) = by.hints(&tab.text, &lexed, caret) {
                hinted(&context, id, caret_at, &hint);
            }

            if let Some(chosen) = tab.completing
                && let Some(taken) = self.offering(&context, id, caret_at, &offers.offers, chosen)
            {
                let offer = &offers.offers[taken];
                let begins = tab.replaces(offers.from..caret, &offer.insert, caret, now);

                tab.selects = Some(begins + offer.caret..begins + offer.caret);
                tab.completing = None;
            }
        }

        if tab.completing.is_none() {
            self.points_at(ui, &laid, tab, by);
        }

        has_focus
    }

    fn does(
        &mut self,
        tab: &mut Tab,
        by: Reads<'_>,
        pressed: &Pressed,
        (caret, chosen): (usize, Range<usize>),
        now: f64,
        goes: &mut Option<Goes>,
    ) {
        if pressed.undoes
            && let Some(back) = tab.undo(caret, now)
        {
            tab.selects = Some(back..back);
            tab.completing = None;
        }

        if pressed.redoes
            && let Some(back) = tab.redo(caret, now)
        {
            tab.selects = Some(back..back);
            tab.completing = None;
        }

        if let Some(chosen) = tab.completing {
            let lexed = by.lexed(&mut self.lexed, &tab.text);
            let offers = by.offers(&tab.text, &lexed, caret);
            let count = offers.offers.len().max(1);

            if pressed.closes {
                tab.completing = None;
            } else if pressed.takes
                && let Some(offer) = offers.offers.get(chosen)
            {
                let begins = tab.replaces(offers.from..caret, &offer.insert, caret, now);

                tab.selects = Some(begins + offer.caret..begins + offer.caret);
                tab.completing = None;
            } else {
                tab.completing =
                    Some((chosen + pressed.down + count * pressed.up - pressed.up % count) % count);
            }
        }

        if pressed.indents {
            let begins = tab.replaces(chosen.clone(), INDENT, caret, now);

            tab.selects = Some(begins + INDENT.len()..begins + INDENT.len());
        }

        if pressed.breaks {
            let line = format!("\n{}", indent_of_the_line(&tab.text, chosen.start));
            let begins = tab.replaces(chosen.clone(), &line, caret, now);

            tab.selects = Some(begins + line.len()..begins + line.len());
        }

        if pressed.finds || pressed.replaces {
            let picked = &tab.text[chosen.clone()];

            if !picked.is_empty() && !picked.contains('\n') {
                self.words.sought = picked.to_owned();
            }

            self.finds = true;
            self.replaces = pressed.replaces;
            self.focuses_the_search = true;
        }

        if pressed.asks_a_line {
            self.goes_to_line = Some(String::new());
            self.focuses_the_line = true;
        }

        if pressed.matches {
            let lexed = by.lexed(&mut self.lexed, &tab.text);

            if let Some(Beside::Paired { other, .. }) =
                brackets::beside(&tab.text, &lexed.all, caret)
            {
                tab.selects = Some(other..other);
            }
        }

        if pressed.goes {
            let lexed = by.lexed(&mut self.lexed, &tab.text);

            *goes = by.goes(&tab.text, &lexed, caret);
        }
    }

    fn laid_out(
        &mut self,
        ui: &mut Ui,
        tab: &mut Tab,
        by: Reads<'_>,
        (id, scrolls_to): (Id, Option<ScrollsTo>),
        stands_at: Option<(usize, bool)>,
    ) -> Laid {
        let whole = ui.available_rect_before_wrap();
        let hair = look::hair(ui.ctx());
        let digits = tab.text.lines().count().max(1).to_string().len().max(2);
        let figure = ui
            .ctx()
            .fonts_mut(|fonts| fonts.glyph_width(&look::code(look::BODY), '0'));

        let gutter = marking::ACROSS + figure * digits as f32 + look::PAD * 2.0;

        ui.painter().rect_filled(whole, 0.0, look::INPUT);

        let faults: Vec<Range<usize>> = tab
            .flaws(&by.reached.lacking)
            .into_iter()
            .map(|flaw| flaw.span)
            .collect();
        let found = if self.finds {
            self.words.found_in(&tab.text, MOST_FOUND)
        } else {
            Vec::new()
        };
        let cached = &mut self.lexed;
        let caret = caret_in(ui.ctx(), id, &tab.text);

        if std::mem::replace(&mut self.caret_was, caret) != caret {
            ui.ctx().request_repaint();
        }

        let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, wrap: f32| {
            let text = buffer.as_str();
            let lexed = by.lexed(cached, text);

            let bracket = brackets::beside(text, &lexed.all, text.floor_char_boundary(caret));
            let faults: Vec<Range<usize>> = faults
                .iter()
                .map(|span| {
                    text.floor_char_boundary(span.start)..text.floor_char_boundary(span.end)
                })
                .chain(bracket.as_ref().and_then(Beside::wrong))
                .collect();
            let paired = bracket.as_ref().map(Beside::marked).unwrap_or_default();

            ui.ctx().fonts_mut(|fonts| {
                fonts.layout_job(coloured(
                    text,
                    &lexed.all,
                    &faults,
                    (&found, &paired),
                    (wrap, hair),
                ))
            })
        };

        let (output, marks) = ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .show(ui, |ui| {
                let behind = ui.painter().add(egui::Shape::Noop);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(gutter);

                    let of_a_pack = tab.pack.as_ref().map(|_| tab.text.clone());
                    let mut only_read = of_a_pack.as_deref();

                    let text: &mut dyn TextBuffer = match &mut only_read {
                        Some(text) => text,
                        None => &mut tab.text,
                    };

                    let output = TextEdit::multiline(text)
                        .id(id)
                        .font(look::code(look::BODY))
                        .frame(Frame::NONE)
                        .margin(Margin::symmetric(0, look::SMALL as i8))
                        .desired_width(ui.available_width() - look::PAD)
                        .min_size(vec2(0.0, whole.height()))
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);

                    output
                        .response
                        .response
                        .clone()
                        .accessible_name(format!("Script {}", tab.path.display()));

                    let caret_line = output
                        .cursor_range
                        .map(|range| {
                            let text = output.galley.text();

                            line_of(text, byte_at(text, range.primary.index.0))
                        })
                        .unwrap_or(0);

                    let margin = whole.with_max_x(output.galley_pos.x - look::SMALL);
                    let lines = lines_in(&output.galley, output.galley_pos, margin);
                    let stands_on = stands_at.map(|(line, _)| line);

                    ui.painter()
                        .set(behind, marking::band_of(&lines, whole, stands_on));

                    for (line, rect) in &lines.each {
                        if !ui.clip_rect().intersects(*rect) {
                            continue;
                        }

                        ui.painter().text(
                            egui::pos2(output.galley_pos.x - look::PAD, lines.middle_of(*rect)),
                            Align2::RIGHT_CENTER,
                            line.to_string(),
                            look::code(look::BODY),
                            if *line == caret_line {
                                look::TEXT
                            } else {
                                look::DIM
                            },
                        );

                        if by.unreached.contains(line) {
                            let at = lines.middle_of(*rect);
                            let dot = egui::pos2(output.galley_pos.x - look::PAD * 0.5, at);

                            ui.painter()
                                .circle_filled(dot, UNREACHED_DOT, look::WARNING);
                        }
                    }

                    marking::paints(
                        ui,
                        &lines,
                        tab,
                        (
                            stands_on,
                            stands_at.is_some_and(|(_, is_the_last)| is_the_last),
                        ),
                    );

                    let marks = tab
                        .is_stopped_at()
                        .then(|| {
                            let pressed = ui.interact(margin, id.with("margin"), Sense::CLICK);
                            let marks = pressed
                                .clicked()
                                .then(|| pressed.interact_pointer_pos())
                                .flatten()
                                .and_then(|at| lines.at(at));

                            marking::hints(pressed, &lines, tab);

                            marks
                        })
                        .flatten();

                    if let Some(ScrollsTo { at, align }) = scrolls_to {
                        let at = output
                            .galley
                            .pos_from_cursor(CCursor::new(chars_before(&tab.text, at)))
                            .translate(output.galley_pos.to_vec2());

                        ui.scroll_to_rect_animation(
                            at.expand(LINES_SEEN_AROUND * ROW),
                            align,
                            ScrollAnimation::none(),
                        );
                    }

                    (output, marks)
                })
                .inner
            })
            .inner;

        Laid {
            galley: output.galley,
            at: output.galley_pos,
            response: output.response.response,
            marks,
        }
    }

    fn offering(
        &self,
        context: &egui::Context,
        id: Id,
        caret: Rect,
        offers: &[Offer],
        chosen: usize,
    ) -> Option<usize> {
        let mut taken = None;
        let room = context.content_rect();
        let width = WIDEST_FLOAT.min(room.width() - look::PAD * 2.0);

        Area::new(id.with("offered"))
            .order(Order::Foreground)
            .fixed_pos(caret.left_bottom() + vec2(0.0, look::TIGHT))
            .constrain(true)
            .show(context, |ui| {
                Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    ScrollArea::vertical()
                        .max_height(ROW * ROWS_OFFERED as f32)
                        .show(ui, |ui| {
                            for (at, offer) in offers.iter().enumerate() {
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), ROW),
                                    Sense::click(),
                                );
                                let marked = if at == chosen {
                                    Marked::Chosen
                                } else {
                                    Marked::Not
                                };

                                look::band(ui, &response, marked);

                                if at == chosen {
                                    response.scroll_to_me_animation(None, ScrollAnimation::none());
                                }

                                let inner = rect.shrink2(vec2(look::PAD, 0.0));
                                let label = inner.with_max_x(inner.left() + inner.width() * 0.45);

                                let detail = inner.with_min_x(label.right() + look::GAP);

                                name_in_code(ui, label, &offer.label, look::of_code(offer.sort));
                                look::name(ui, detail, &offer.detail, look::DIM);

                                if response.clicked() {
                                    taken = Some(at);
                                    context.memory_mut(|memory| memory.request_focus(id));
                                }
                            }
                        });
                });
            });

        taken
    }

    fn points_at(&mut self, ui: &Ui, laid: &Laid, tab: &Tab, by: Reads<'_>) {
        let Some(pointer) = ui.input(|input| input.pointer.hover_pos()) else {
            return;
        };

        if !laid.response.hovered() || ui.input(|input| input.pointer.any_down()) {
            return;
        }

        let at = laid.galley.cursor_from_pos(pointer - laid.at);
        let offset = byte_at(&tab.text, at.index.0);
        let under = tab.text[offset..]
            .chars()
            .next()
            .filter(|letter| is_a_letter_of_a_name(*letter));

        let offset = if under.is_some() {
            offset
        } else {
            tab.text[..offset]
                .char_indices()
                .next_back()
                .map_or(offset, |(before, _)| before)
        };

        let lexed = by.lexed(&mut self.lexed, &tab.text);
        let Some((span, said)) = by.tells(&tab.text, &lexed, offset) else {
            return;
        };

        let from = laid
            .galley
            .pos_from_cursor(CCursor::new(chars_before(&tab.text, span.start)))
            .translate(laid.at.to_vec2());
        let to = laid
            .galley
            .pos_from_cursor(CCursor::new(chars_before(&tab.text, span.end)))
            .translate(laid.at.to_vec2());

        let is_over = from.min.y <= pointer.y
            && pointer.y <= from.max.y
            && from.left() <= pointer.x
            && (pointer.x <= to.left() || to.min.y > from.min.y);

        if is_over {
            laid.response
                .clone()
                .on_hover_ui_at_pointer(|ui| told(ui, (by.scripting, by.tongue), &said));
        }
    }

    fn reference(&mut self, ui: &mut Ui, scripts: &mut Scripts, scripting: &Scripting) {
        ui.spacing_mut().item_spacing.y = 0.0;

        look::head(ui, |ui| {
            look::search(ui, &mut self.looked_up, ui.available_width());
        });
        look::rule(ui);

        if let Some(entry) = scripts.shows {
            self.marked = Some(entry);
            self.looked_up.clear();
        }

        let sought = self.looked_up.to_lowercase();
        let shows = scripts.shows.take();
        let tongue = scripts.front().map(|tab| tab.tongue).unwrap_or_default();
        let by = (scripting, tongue);
        let is_sought = |name: &str| sought.is_empty() || name.to_lowercase().contains(&sought);

        ScrollArea::vertical()
            .id_salt("reference")
            .auto_shrink(false)
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(look::PAD as i8, look::PAD as i8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = look::SMALL;

                        if tongue == Tongue::Slang {
                            for shelf in &slang::SHELVES {
                                section(ui, shelf.named);

                                for word in shelf.words.iter().filter(|word| is_sought(word.name)) {
                                    self.entry(ui, by, &word.told(), false);
                                }
                            }

                            return;
                        }

                        let entry = |ui: &mut Ui, of: Entry, said: &Told| {
                            let response = ui
                                .scope(|ui| self.entry(ui, by, said, self.marked == Some(of)))
                                .response;

                            if shows == Some(of) {
                                response.scroll_to_me_animation(
                                    Some(Align::TOP),
                                    ScrollAnimation::none(),
                                );
                            }
                        };

                        section(ui, "Hooks");

                        for hook in scripting.hooks.iter().filter(|hook| is_sought(hook.name())) {
                            entry(ui, Entry::Hook(*hook), &of_a_hook(*hook));
                        }

                        section(ui, "Verbs");

                        for name in scripting
                            .verb_names()
                            .into_iter()
                            .filter(|name| is_sought(name))
                        {
                            let verbs: Vec<&Verb> = scripting.verbs_named(name).collect();

                            if let Some(said) = of_verbs(&verbs) {
                                entry(ui, Entry::Verb(name), &said);
                            }
                        }

                        section(ui, "Handles");

                        for handle in scripting
                            .handles
                            .iter()
                            .filter(|handle| is_sought(handle.name))
                        {
                            let mut said = of_a_handle(handle);

                            said.takes = handle
                                .members
                                .iter()
                                .map(|member| {
                                    format!("{}: {}", member.written_of(handle), member.says)
                                })
                                .collect();
                            said.example = String::new();

                            entry(ui, Entry::Handle(handle.name), &said);
                        }

                        section(ui, "Parts");

                        for part in scripting.parts.iter().filter(|part| is_sought(part.name)) {
                            entry(ui, Entry::Part(part.name), &of_a_part(part));
                        }
                    });
            });
    }

    fn entry(&self, ui: &mut Ui, by: (&Scripting, Tongue), said: &Told, is_marked: bool) {
        let frame = Frame::new()
            .inner_margin(Margin::symmetric(look::PAD as i8, look::SMALL as i8))
            .fill(if is_marked {
                look::RAISED
            } else {
                Color32::TRANSPARENT
            })
            .corner_radius(look::ROUND);

        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());

            for written in &said.written {
                code_of(ui, by, written);
            }

            ui.add(Label::new(RichText::new(&said.says).color(look::QUIET)).wrap());

            for takes in &said.takes {
                ui.add(Label::new(RichText::new(takes).color(look::DIM)).wrap());
            }

            if let Some(gives) = &said.gives {
                ui.add(Label::new(RichText::new(format!("gives {gives}")).color(look::DIM)).wrap());
            }

            if !said.example.is_empty() {
                code_of(ui, by, &said.example);
            }
        });

        if is_marked {
            let rect = shown.response.rect;

            ui.painter()
                .rect_filled(rect.with_max_x(rect.left() + look::RULE), 0.0, look::ACCENT);
        }
    }
}

fn of_a_pack(ui: &mut Ui, pack: &str) -> bool {
    let is_copied = look::head(ui, |ui| {
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let is_copied = ui
                .button(COPIES_A_SCRIPT)
                .on_hover_text(
                    "Written among the scripts of the project and opened here.\n\
                     What names the one of the pack goes on with that.",
                )
                .clicked();
            let left = ui.available_rect_before_wrap();

            look::name(ui, left, &format!("Read only, of {pack}"), look::QUIET);

            is_copied
        })
        .inner
    });

    look::rule(ui);

    is_copied
}

fn section(ui: &mut Ui, said: &str) {
    ui.add_space(look::SMALL);
    ui.label(
        RichText::new(said)
            .size(look::SMALL_TYPE)
            .family(look::strong())
            .color(look::DIM),
    );
}

fn name_in_code(ui: &Ui, within: Rect, said: &str, colour: Color32) {
    let galley = ui.painter().layout(
        said.to_owned(),
        look::code(look::BODY),
        colour,
        f32::INFINITY,
    );
    let galley = if galley.size().x > within.width() {
        egui::WidgetText::from(
            RichText::new(said)
                .font(look::code(look::BODY))
                .color(colour),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            within.width().max(0.0),
            egui::TextStyle::Monospace,
        )
    } else {
        galley
    };
    let start = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), within)
        .min;

    ui.painter_at(within).galley(start, galley, colour);
}

fn hinted(context: &egui::Context, id: Id, caret: Rect, hint: &Hint) {
    let room = context.content_rect();
    let width = WIDEST_FLOAT.min(room.width() - look::PAD * 2.0);

    Area::new(id.with("hinted"))
        .order(Order::Foreground)
        .fixed_pos(caret.left_top() - vec2(0.0, look::TIGHT))
        .pivot(Align2::LEFT_BOTTOM)
        .constrain(true)
        .interactable(false)
        .show(context, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(width);

                let mut job = LayoutJob::default();
                let plain = TextFormat {
                    font_id: look::code(look::BODY),
                    color: look::QUIET,
                    ..TextFormat::default()
                };
                let current = TextFormat {
                    color: look::BRIGHT,
                    underline: Stroke::new(look::hair(context), look::BRIGHT),
                    ..plain.clone()
                };

                job.wrap.max_width = width;
                job.append(
                    &hint.name,
                    0.0,
                    TextFormat {
                        color: look::VERB,
                        ..plain.clone()
                    },
                );
                job.append("(", 0.0, plain.clone());

                for (at, takes) in hint.takes.iter().enumerate() {
                    if at > 0 {
                        job.append(", ", 0.0, plain.clone());
                    }

                    let format = if at == hint.argument {
                        current.clone()
                    } else {
                        plain.clone()
                    };

                    job.append(takes, 0.0, format);
                }

                let closes = match &hint.gives {
                    Some(gives) => format!(") gives {gives}"),
                    None => ")".to_owned(),
                };

                job.append(&closes, 0.0, plain);

                ui.add(Label::new(job).wrap());
                ui.add(Label::new(RichText::new(&hint.says).color(look::TEXT)).wrap());
            });
        });
}

fn flaws(ui: &mut Ui, tab: &Tab, reached: &Reached) -> Option<Range<usize>> {
    let flaws = tab.flaws(&reached.lacking);

    if flaws.is_empty() {
        look::quiet(
            ui,
            match (tab.is_checked(), tab.is_read_by_nothing()) {
                (false, _) => "Looking for faults",
                (true, false) => "No faults",

                (true, true) => {
                    "It has no surfaceAt and no code of a material imports it, so nothing checks it"
                }
            },
        );

        return None;
    }

    let mut goes = None;

    ScrollArea::vertical()
        .id_salt(("faults", tab.serial))
        .auto_shrink(false)
        .show_rows(ui, ROW, flaws.len(), |ui, rows| {
            for flaw in &flaws[rows] {
                if flaw_row(ui, flaw) {
                    goes = Some(flaw.span.clone());
                }
            }
        });

    goes
}

fn unreadable_rows(ui: &mut Ui, wrong: &[(PathBuf, Unreadable)], asks: &mut Vec<Ask>) {
    look::quiet(ui, ELSEWHERE);

    ScrollArea::vertical()
        .id_salt("elsewhere")
        .auto_shrink(false)
        .show_rows(ui, ROW, wrong.len(), |ui, rows| {
            for (path, wrong) in &wrong[rows] {
                if unreadable_row(ui, path, wrong) {
                    asks.push(Ask::GoToLine {
                        path: path.clone(),
                        line: wrong.line,
                    });
                }
            }
        });
}

fn unreadable_row(ui: &mut Ui, path: &Path, wrong: &Unreadable) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let place = format!("{file}:{}", wrong.line);

    look::named(ui, &response, &format!("{place}: {}", wrong.says));
    look::band(ui, &response, Marked::Not);

    let inside = rect.shrink2(vec2(look::PAD, 0.0));
    let at = inside.with_max_x(inside.left() + inside.width() * 0.3);

    let said = inside.with_min_x(at.right() + look::GAP);

    look::name(ui, at, &place, look::WRONG);
    look::name(ui, said, &wrong.says, look::TEXT);

    response
        .on_hover_text(format!(
            "{}\n{}\nClick to open it there",
            path.display(),
            wrong.says
        ))
        .clicked()
}

fn flaw_row(ui: &mut Ui, flaw: &Flaw) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());

    look::named(
        ui,
        &response,
        &format!(
            "Line {}, column {}: {}",
            flaw.at.line, flaw.at.column, flaw.says
        ),
    );
    look::band(ui, &response, Marked::Not);

    let inside = rect.shrink2(vec2(look::PAD, 0.0));
    let place = inside.with_max_x(inside.left() + WHERE);

    let said = inside.with_min_x(place.right() + look::GAP);

    look::name(
        ui,
        place,
        &format!("{}:{}", flaw.at.line, flaw.at.column),
        look::WRONG,
    );
    look::name(ui, said, &flaw.says, look::TEXT);

    let found = if flaw.is_of_the_game {
        "The game found it as it ran\n"
    } else {
        ""
    };

    response
        .on_hover_text(format!("{}\n{found}Click to go to it", flaw.says))
        .clicked()
}
