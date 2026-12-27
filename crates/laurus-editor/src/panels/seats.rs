use std::time::Duration;

use egui::{
    Align, FontId, Layout, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, vec2,
};
use laurus_runtime::{
    NetworkConditions, Player,
    settings::{Kind, NetworkChosen, OUTAGE_EVERY, OUTAGE_LASTS, Setting},
};

use crate::{
    aloud,
    bench::{Ask, Bench},
    glyph::Icon,
    look,
    together::{Comes, Joined, Seat, Seats, called},
    views::beside_one_another,
};

const CAPTION: f32 = look::CONTROL + look::SMALL;
const LEAST_CAPTION_ON_ONE_ROW: f32 = 232.0;
pub const THE_NETWORK_BETWEEN_THEM: &str = "The network between them";
const ON_ONE_MACHINE: &str = "Network";
pub const GOES_DEAD_FOR_A_MOMENT: &str = "Goes dead for a moment";
pub const GOES_DEAD_NOW: &str = "Goes dead now";
pub const SPEAKS: &str = "Speaks with a made-up voice";
pub const YOUR_MICROPHONE: &str = "Your microphone";
const CUTS: [(&str, Duration); 3] = [
    ("For a second", Duration::from_secs(1)),
    ("For three seconds", Duration::from_secs(3)),
    ("For six seconds", Duration::from_secs(6)),
];

fn network_said(seats: &Seats) -> String {
    let kind = if seats.network.kind == 0 {
        ON_ONE_MACHINE.to_owned()
    } else {
        look::spoken(seats.network_named())
    };

    if seats.network.outage == 0 {
        kind
    } else {
        format!("{kind}, goes dead")
    }
}

fn joined_over(seats: &Seats) -> String {
    let over = match seats.network.kind {
        0 => "on this machine".to_owned(),
        _ => format!("over a {} network", seats.network_named()),
    };

    if seats.network.outage == 0 {
        return over;
    }

    let said = |setting: Setting, value: usize| setting.shown(value as f32).to_lowercase();

    format!(
        "{over}, going dead for {} every {}",
        said(OUTAGE_LASTS, seats.network.outage),
        said(OUTAGE_EVERY, seats.network.every)
    )
}

fn state_of(seat: Option<&Seat>) -> String {
    let Some(seat) = seat else {
        return "Hosts".to_owned();
    };

    seat.is_said_to()
        .map(str::to_owned)
        .or_else(|| {
            let measured = seat.measured?;

            Some(format!(
                "{} ms, {:.1}% lost",
                measured.there_and_back.as_millis(),
                measured.lost * 100.0
            ))
        })
        .unwrap_or_default()
}

fn told_in_full(seat: &Seat, seats: &Seats) -> String {
    let over = joined_over(seats);
    let measured = seat
        .measured
        .map(|measured| format!(", {measured}"))
        .unwrap_or_default();
    let state = seat
        .is_said_to()
        .map(|said| format!(", {said}"))
        .unwrap_or_default();

    format!("{}, joined {over}{measured}{state}", seat.named())
}

fn caption(ui: &mut Ui, bench: &mut Bench, strip: Rect, seat: Option<&Seat>) {
    let named = seat.map_or_else(|| called(Player::FIRST), Seat::named);
    let joined = seat.map(|seat| seat.joined);
    let has_the_keys = bench.seats.has_the_keys == joined;

    ui.painter().rect_filled(strip, 0.0, look::UNDER_ALL);

    let of_the_name = (strip.height() > CAPTION).then(|| {
        strip
            .with_max_y(strip.top() + CAPTION)
            .shrink2(vec2(look::PAD, 0.0))
    });
    let of_the_controls = strip.with_min_y(strip.bottom() - CAPTION);

    let within = UiBuilder::new()
        .max_rect(of_the_controls.shrink2(vec2(look::PAD, 0.0)))
        .id_salt(("the caption of", joined))
        .layout(Layout::right_to_left(Align::Center));

    ui.scope_builder(within, |ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        if let Some(seat) = seat {
            let joined = seat.joined;

            if look::icon_button(ui, Icon::Close, &format!("{named} leaves"))
                .on_hover_text("They leave, and the game goes on")
                .clicked()
            {
                bench.asks.push(Ask::OneLeaves(joined));
            }

            network(ui, bench, seat);
        } else {
            microphone(ui, bench);
        }

        let left = of_the_name.unwrap_or_else(|| ui.available_rect_before_wrap());

        names(ui, left, &named, &state_of(seat), has_the_keys);
    });
}

fn choices(ui: &mut Ui, setting: Setting, chosen: &mut usize) {
    let Kind::Choice(names) = setting.kind else {
        return;
    };

    for at in 0..names.len() {
        look::choice(ui, chosen, at, setting.shown(at as f32));
    }
}

fn outages(ui: &mut Ui, chosen: &mut NetworkChosen) {
    ui.menu_button(GOES_DEAD_FOR_A_MOMENT, |ui| {
        choices(ui, OUTAGE_LASTS, &mut chosen.outage);
        ui.separator();
        ui.label("Every");
        choices(ui, OUTAGE_EVERY, &mut chosen.every);
    })
    .response
    .on_hover_text(chosen.conditions().to_string());
}

fn cuts(ui: &mut Ui, bench: &mut Bench, joined: Joined) {
    ui.menu_button(GOES_DEAD_NOW, |ui| {
        for (named, lasts) in CUTS {
            if ui.button(named).clicked() {
                bench.asks.push(Ask::GoesDead(joined, lasts));
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("Cuts their line, which comes back by itself");
}

fn voice(ui: &mut Ui, bench: &mut Bench, seat: &Seat) {
    let mut speaks = seat.speaks;

    if ui
        .checkbox(&mut speaks, SPEAKS)
        .on_hover_text("They are heard by the others as if they had a microphone")
        .changed()
    {
        bench.asks.push(Ask::Speaks(seat.joined, speaks));
    }
}

fn microphone(ui: &mut Ui, bench: &mut Bench) {
    let mut hears = bench.seats.hears_the_microphone;

    if ui
        .checkbox(&mut hears, YOUR_MICROPHONE)
        .on_hover_text("Those who joined hear you until the game is stopped")
        .changed()
    {
        bench.asks.push(Ask::HearsTheMicrophone(hears));
    }
}

fn network(ui: &mut Ui, bench: &mut Bench, seat: &Seat) {
    let mut chosen = bench.seats.network;

    look::flat(ui, |ui| {
        ui.menu_button((network_said(&bench.seats), Icon::Open.atom()), |ui| {
            for (at, (name, conditions)) in NetworkConditions::KINDS.into_iter().enumerate() {
                look::choice(ui, &mut chosen.kind, at, look::spoken(name))
                    .on_hover_text(conditions.to_string());
            }

            ui.separator();
            outages(ui, &mut chosen);
            cuts(ui, bench, seat.joined);
            ui.separator();
            voice(ui, bench, seat);
        })
        .response
        .on_hover_text(THE_NETWORK_BETWEEN_THEM);
    });

    if chosen != bench.seats.network {
        bench.asks.push(Ask::PlayOver(chosen));
    }
}

fn names(ui: &Ui, within: Rect, named: &str, state: &str, has_the_keys: bool) {
    let tone = if has_the_keys {
        look::SUCCESS
    } else {
        look::QUIET
    };
    let laid = |said: &str, font| {
        ui.painter()
            .layout_no_wrap(said.to_owned(), font, look::QUIET)
            .size()
            .x
    };

    Icon::Person.paint(
        ui.painter(),
        within.left_center() + vec2(look::ICON * 0.5, 0.0),
        tone,
    );

    let words = within.with_min_x(within.left() + look::ICON + look::GAP);
    let wide = laid(named, FontId::new(look::BODY, look::medium()));

    look::named_in(
        ui,
        words,
        named,
        if has_the_keys {
            look::TEXT
        } else {
            look::QUIET
        },
        look::medium(),
    );

    let beside = words.with_min_x(words.left() + wide + look::PAD);

    if laid(state, FontId::proportional(look::SMALL_TYPE)) <= beside.width() {
        look::said_in(
            ui,
            beside,
            state,
            look::DIM,
            FontId::proportional(look::SMALL_TYPE),
        );
    }
}

fn is_seen(ui: &Ui, bench: &mut Bench, within: Rect, seat: &mut Seat) {
    let hears = Sense::click_and_drag() | Sense::hover();
    let id = ui.scope_id().with(("who joined", seat.joined));

    let response = ui.interact(within, id, hears);
    let is_playing = seat.comes.is_playing();

    seat.shown_in = within;
    seat.canvas = Some(response.id);
    seat.is_hovered = response.hovered();

    if let Some(said) = seat.is_said_to() {
        waits(ui, within, said, seat.comes);
    }

    let pressed = aloud::pressed(ui, &response);

    if is_playing && pressed.opens {
        bench.asks.push(Ask::KeysGoTo(Some(seat.joined)));
    }

    is_told(ui, bench, &response, seat);
}

fn waits(ui: &Ui, within: Rect, said: &str, comes: Comes) {
    let painter = ui.painter_at(within);

    if comes == Comes::OpensTheScene {
        painter.rect_filled(within, 0.0, look::WINDOW);
    }

    let text = painter.layout(
        said.to_owned(),
        FontId::proportional(look::BODY),
        look::QUIET,
        (within.width() - 4.0 * look::PAD).max(0.0),
    );
    let behind = Rect::from_center_size(
        within.center(),
        text.size() + vec2(2.0 * look::PAD, 2.0 * look::SMALL),
    );

    painter.rect_filled(behind, look::ROUND, look::GLASS);
    painter.galley(behind.min + vec2(look::PAD, look::SMALL), text, look::QUIET);
}

fn is_told(ui: &Ui, bench: &Bench, response: &Response, seat: &Seat) {
    if bench.seats.has_the_keys == Some(seat.joined) {
        has_the_keys(ui, response.rect);
    }

    aloud::ring(ui, response, response.rect);

    if aloud::is_read(ui.ctx()) {
        let goes_in = if seat.comes.is_playing() {
            ". Enter goes into the game as they play it, F4 goes on to the next player"
        } else {
            ""
        };

        look::named_as(
            ui,
            response,
            Role::Canvas,
            &format!("{}{goes_in}", told_in_full(seat, &bench.seats)),
        );
    }
}

pub fn has_the_keys(ui: &Ui, within: Rect) {
    ui.painter_at(within).rect_stroke(
        within,
        look::SHEET,
        Stroke::new(look::RULE, look::SUCCESS),
        StrokeKind::Inside,
    );
}

pub fn shares_the_view(ui: &mut Ui, bench: &mut Bench, whole: Rect) -> Rect {
    if !bench.seats.is_anyone_there() {
        return whole;
    }

    let mut others = std::mem::take(&mut bench.seats.others);

    let cells = beside_one_another(whole, others.len() + 1, ui.pixels_per_point());
    let between = ui.painter_at(whole);

    for cell in &cells {
        between.rect_stroke(
            *cell,
            0.0,
            Stroke::new(look::TIGHT, look::UNDER_ALL),
            StrokeKind::Outside,
        );
    }

    let parted = |cell: Rect| {
        let rows = if cell.width() < LEAST_CAPTION_ON_ONE_ROW {
            2.0
        } else {
            1.0
        };

        cell.split_top_bottom_at_y(cell.top() + rows * CAPTION)
    };
    let (of_the_host, own) = parted(cells[0]);

    caption(ui, bench, of_the_host, None);

    for (seat, cell) in others.iter_mut().zip(&cells[1..]) {
        let (above, below) = parted(*cell);

        caption(ui, bench, above, Some(seat));
        is_seen(ui, bench, below, seat);
    }

    bench.seats.others = others;
    aloud::says(ui, "who has the keys", &who_has_them(&bench.seats));

    own
}

fn who_has_them(seats: &Seats) -> String {
    let named = seats
        .who_has_the_keys()
        .map_or_else(|| called(Player::FIRST), Seat::named);

    format!("{named} has the keys")
}

pub fn is_over(seats: &Seats) -> Option<Joined> {
    seats
        .others
        .iter()
        .find(|seat| seat.is_hovered && seat.comes.is_playing())
        .map(|seat| seat.joined)
}

#[cfg(test)]
mod tests {
    use laurus_runtime::settings::NetworkChosen;

    use super::{joined_over, network_said};
    use crate::together::Seats;

    fn seats(kind: usize, outage: usize, every: usize) -> Seats {
        Seats {
            network: NetworkChosen {
                kind,
                outage,
                every,
            },
            ..Seats::default()
        }
    }

    #[test]
    fn what_is_chosen_is_told_by_the_menu_and_to_a_reader() {
        assert_eq!(network_said(&seats(0, 0, 1)), "Network");
        assert_eq!(network_said(&seats(2, 0, 1)), "Poor");
        assert_eq!(network_said(&seats(0, 2, 0)), "Network, goes dead");
        assert_eq!(network_said(&seats(2, 2, 0)), "Poor, goes dead");
        assert_eq!(joined_over(&seats(0, 0, 1)), "on this machine");
        assert_eq!(
            joined_over(&seats(2, 2, 0)),
            "over a poor network, going dead for a second every ten seconds"
        );
    }
}
