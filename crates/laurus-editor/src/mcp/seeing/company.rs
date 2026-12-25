use glam::DVec3;
use laurus_render::Gpu;
use laurus_runtime::{Folders, Game, Net, NetworkTraffic, Player, Scenario, Stage, Tape, Wish};
use laurus_scene::Scene;
use serde_json::{Value, json};

use super::{
    Controls, Looking, Other, Play, Playing, follows, knows_the_script, seconds_at,
    shows_what_is_looked_at, told_of_faults,
};
use crate::{
    log::{Message, Messages},
    mcp::{changing::Tried, held::Open, refusal::Result, telling},
};

enum Theirs {
    OnAStage(Box<Stage>),
    Alone(Box<Scenario>),
}

#[derive(Clone, Copy)]
struct Apart {
    last: f64,
    most: f64,
}

pub(super) struct Company<'a> {
    pub(super) number: usize,
    theirs: Theirs,
    controls: Controls<'a>,
    joined_at: Option<u32>,
    plays: Option<Player>,
    apart: Option<Apart>,
    stands_on_the_host: Option<Value>,
    asked_to_be_left: bool,
}

fn over_the_network(host: &Net, other: &Other<'_>) -> Result<Net> {
    Ok(Net::that_joins(host)?.over(other.network))
}

fn knowing(play: &Play<'_>, looks: &Other<'_>) -> Result<Game> {
    let mut game = Game::default();

    if let Some(script) = play.script {
        knows_the_script(&mut game, script)?;
    }

    shows_what_is_looked_at(&mut game, &looks.looks);

    Ok(game)
}

pub(super) fn on_stages<'a>(
    gpu: &Gpu,
    host: &mut Stage,
    (open, folders): (&Open, &Folders),
    play: &Play<'a>,
) -> Result<Vec<Company<'a>>> {
    if play.others.is_empty() {
        return Ok(Vec::new());
    }

    let hosting = Net::on_this_machine()?;
    let scene = host.written().cloned().unwrap_or_default();
    let mut company = Vec::new();

    for (index, other) in play.others.iter().enumerate() {
        play.messages.is_by(Some(index + 1));

        let mut stage = Stage::open_to_edit(gpu, open.document.path(), folders, Game::default())?;

        follows(&mut stage, &scene, play.script, &open.document)?;
        stage.plays_what_another_does(host, knowing(play, other)?)?;
        stage
            .game
            .world
            .insert_resource(over_the_network(&hosting, other)?);
        play.messages.is_by(None);

        company.push(Company::of(
            index + 1,
            Theirs::OnAStage(Box::new(stage)),
            other,
        ));
    }

    host.game.world.insert_resource(hosting);

    Ok(company)
}

pub(super) fn alone<'a>(
    host: &mut Scenario,
    (scene, open, folders): (&Scene, &Open, &Folders),
    play: &Play<'a>,
) -> Result<Vec<Company<'a>>> {
    if play.others.is_empty() {
        return Ok(Vec::new());
    }

    let hosting = Net::on_this_machine()?;
    let mut company = Vec::new();

    for (index, other) in play.others.iter().enumerate() {
        play.messages.is_by(Some(index + 1));

        let mut scenario = Scenario::of_what_is_edited(
            open.document.path(),
            scene,
            open.document.prefabs(),
            folders,
            knowing(play, other)?,
        )?;

        scenario
            .game
            .world
            .insert_resource(over_the_network(&hosting, other)?);
        play.messages.is_by(None);

        company.push(Company::of(
            index + 1,
            Theirs::Alone(Box::new(scenario)),
            other,
        ));
    }

    host.game.world.insert_resource(hosting);

    Ok(company)
}

fn told_of_traffic(traffic: NetworkTraffic) -> (Value, Value) {
    let sent = json!({
        "datagrams": traffic.sent,
        "bytes": traffic.bytes_sent,
        "lost": traffic.sent_and_lost,
    });
    let heard = json!({
        "datagrams": traffic.heard,
        "bytes": traffic.bytes_heard,
        "lost": traffic.heard_and_lost,
    });

    (sent, heard)
}

fn in_thousandths(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

impl<'a> Company<'a> {
    fn of(number: usize, theirs: Theirs, other: &'a Other<'a>) -> Self {
        Self {
            number,
            theirs,
            controls: Controls::of(&other.hands, &other.looks),
            joined_at: None,
            plays: None,
            apart: None,
            stands_on_the_host: None,
            asked_to_be_left: false,
        }
    }

    pub(super) fn playing(&mut self) -> Playing<'_> {
        match &mut self.theirs {
            Theirs::OnAStage(stage) => Playing::OnAStage(stage),
            Theirs::Alone(scenario) => Playing::Alone(scenario),
        }
    }

    const fn game(&mut self) -> &mut Game {
        match &mut self.theirs {
            Theirs::OnAStage(stage) => &mut stage.game,
            Theirs::Alone(scenario) => &mut scenario.game,
        }
    }

    pub(super) fn looks_at(
        &mut self,
        step: u32,
        looking: Looking<'_>,
        pictures: &mut Vec<Vec<u8>>,
    ) -> Result<()> {
        let mut playing = match &mut self.theirs {
            Theirs::OnAStage(stage) => Playing::OnAStage(stage),
            Theirs::Alone(scenario) => Playing::Alone(scenario),
        };

        self.controls
            .looks_at(&mut playing, step, looking, pictures)
    }

    pub(super) fn takes_a_step(
        &mut self,
        step: u32,
        changes: Option<&Tried>,
        looking: Looking<'_>,
        pictures: &mut Vec<Vec<u8>>,
    ) -> Result<()> {
        if let Some(tried) = changes {
            self.playing().takes_what_is_changed(tried)?;
        }

        self.looks_at(step, looking, pictures)?;

        let mut playing = match &mut self.theirs {
            Theirs::OnAStage(stage) => Playing::OnAStage(stage),
            Theirs::Alone(scenario) => Playing::Alone(scenario),
        };

        self.controls.does_what_is_due(playing.game(), step)?;
        playing.goes_on(Tape::STEP, None)?;
        self.controls.hears_what_was_chosen(playing.game(), step);

        let is_left = playing.takes_wishes().contains(&Wish::Leave);

        if is_left && let Some(mut net) = playing.game().world.get_resource_mut::<Net>() {
            net.leaves();
            self.asked_to_be_left = true;
        }

        Ok(())
    }

    pub(super) fn is_measured_against(&mut self, host: &mut Game, step: u32) {
        let Some(net) = self.game().world.get_resource::<Net>() else {
            return;
        };

        let (is_told, plays) = (net.is_told_the_world(), net.plays_as());

        if !is_told {
            return;
        }

        self.joined_at.get_or_insert(step + 1);
        self.plays = plays.or(self.plays);

        let Some(player) = self.plays else {
            return;
        };

        let (Some(there), Some(here)) = (
            host.stands_player(player),
            self.game().stands_player(player),
        ) else {
            return;
        };

        let last = DVec3::distance(there.at, here.at);
        let most = self.apart.map_or(last, |apart| apart.most.max(last));

        self.apart = Some(Apart { last, most });
        self.stands_on_the_host = Some(telling::stands(&there));
    }

    pub(super) fn told(&mut self, messages: &Messages, played: u32) -> Value {
        let number = self.number;
        let logged: Vec<Message> = messages.looked_over(|all| {
            all.iter()
                .filter(|message| message.by == Some(number))
                .cloned()
                .collect()
        });
        let traffic = self
            .game()
            .world
            .get_resource::<Net>()
            .map(Net::traffic)
            .unwrap_or_default();
        let left_because = if self.asked_to_be_left {
            Some("its game asked to be left")
        } else {
            self.game().why_no_longer_with_others()
        };
        let faults = told_of_faults(&self.game().world);
        let at_the_end = self.playing().where_one_is();

        let (sent, heard) = told_of_traffic(traffic);

        let mut told = json!({
            "joined": self.joined_at.is_some(),
            "sent": sent,
            "heard": heard,
            "script_faults": faults,
        });

        if let Some(step) = self.joined_at {
            told["joined_after_seconds"] = json!(in_thousandths(seconds_at(step)));
            told["plays_as"] = self.plays.map_or_else(
                || json!("nobody: it watches, as the game has no one for it to play"),
                |player| json!(player.number()),
            );
        }

        if let Some(apart) = self.apart {
            told["apart_at_the_end"] = json!(in_thousandths(apart.last));
            told["apart_at_most"] = json!(in_thousandths(apart.most));
        }

        if let Some(stands) = self.stands_on_the_host.take() {
            told["stands_as_the_host_has_it"] = stands;
        }

        if !at_the_end.is_empty() {
            told["at_the_end"] = Value::Object(at_the_end);
        }

        if !logged.is_empty() {
            told["log"] = telling::messages(&logged);
        }

        if let Some(why) = left_because {
            told["left_because"] = json!(why);
        }

        if self.controls.hands.asked.is_empty() && self.controls.hands.chooses.is_empty() {
            told["did_nothing"] = json!("no hands were given for it");
        }

        self.controls.tells(&mut told, played);

        told
    }
}
