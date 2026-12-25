use std::{collections::BTreeSet, path::Path, sync::Arc, time::Duration};

use egui::Rect;
use laurus_platform::{Event, Size};
use laurus_render::{Effort, Glance, Gpu, Lit, Overlay};
use laurus_runtime::{
    Another, Arriving, Changed, Desk, During, Folders, Game, Guest, Has, MadeUpMicrophones,
    Measured, Microphones, Net, NetworkConditions, Player, Rumble, Stage, Wish,
    settings::NetworkChosen,
};
use laurus_scene::{Id, Scene};
use laurus_script::Halt;
use tracing::Level;

use crate::{
    document::Document,
    error::{Error, Result},
    face::pixels_of,
    log::Messages,
    passed::Passed,
    views::MOST_WHO_JOIN,
};

const ONE_FRAME_IN_WITHOUT_THE_KEYS: u32 = 2;
const NOWHERE: Rect = Rect::ZERO;
const LOWEST_VOICE: f32 = 105.0;
const HIGHER_BY: f32 = 22.0;
const VOICES_TOLD_APART: u64 = 7;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Joined(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comes {
    OpensTheScene,
    WaitsForTheHost,
    PlaysNobody,
    IsAlone,
    Plays(Player),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub joined: Joined,
    pub comes: Comes,
    pub measured: Option<Measured>,
    pub shown_in: Rect,
    pub canvas: Option<egui::Id>,
    pub is_hovered: bool,
    pub speaks: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seats {
    pub others: Vec<Seat>,
    pub has_the_keys: Option<Joined>,
    pub network: NetworkChosen,
    pub hears_the_microphone: bool,
}

enum Coming {
    IsAsked,
    Opens(Arriving),
    Is(Box<Guest>),
}

struct Other {
    joined: Joined,
    coming: Coming,
    passed: Passed,
    is_passed_to: bool,
    speaks: bool,
}

#[derive(Default)]
pub struct Together {
    others: Vec<Other>,
    given: u64,
    has_the_keys: Option<Joined>,
    left: Vec<Other>,
    hears_the_microphone: bool,
    stood_last: Option<Joined>,
}

fn in_turn(count: usize, stood_last: Option<usize>) -> impl Iterator<Item = usize> {
    let begins = stood_last.map_or(0, |at| at + 1);

    (begins..count).chain(0..begins.min(count))
}

pub struct Frame<'a> {
    pub during: During<'a>,
    pub events: &'a [Event],
    pub desk: Option<&'a mut Desk>,
    pub seats: &'a Seats,
    pub pixels_a_point: f32,
    pub size: Size,
    pub is_in_the_game: bool,
    pub with_escape: bool,
}

impl Comes {
    fn of(guest: &Guest) -> Self {
        let Some(net) = guest.net() else {
            return Self::IsAlone;
        };

        match net.plays_as() {
            Some(player) => Self::Plays(player),
            None if net.is_told_the_world() => Self::PlaysNobody,
            None if net.joins() => Self::WaitsForTheHost,
            None => Self::IsAlone,
        }
    }

    pub const fn is_playing(self) -> bool {
        matches!(self, Self::Plays(_))
    }

    const fn is_on_the_way(self) -> bool {
        matches!(self, Self::OpensTheScene | Self::WaitsForTheHost)
    }
}

impl Seat {
    pub fn named(&self) -> String {
        match self.comes {
            Comes::Plays(player) => called(player),
            _ => "One who joins".to_owned(),
        }
    }

    pub const fn is_said_to(&self) -> Option<&'static str> {
        match self.comes {
            Comes::OpensTheScene => Some("Opens the scene…"),
            Comes::WaitsForTheHost => Some("Joins…"),
            Comes::PlaysNobody => Some("The scene has nobody left to play"),
            Comes::IsAlone => Some("Is not in the game any more"),
            Comes::Plays(_) => None,
        }
    }
}

impl Seats {
    pub const fn is_anyone_there(&self) -> bool {
        !self.others.is_empty()
    }

    pub const fn has_room(&self) -> bool {
        self.others.len() < MOST_WHO_JOIN
    }

    pub fn who_has_the_keys(&self) -> Option<&Seat> {
        let joined = self.has_the_keys?;

        self.others.iter().find(|seat| seat.joined == joined)
    }

    pub fn network_named(&self) -> &'static str {
        NetworkConditions::KINDS
            .get(self.network.kind)
            .map_or(NetworkConditions::KINDS[0].0, |(name, _)| name)
    }

    pub fn after_the_one_with_the_keys(&self) -> Option<Joined> {
        let at = self
            .others
            .iter()
            .position(|seat| Some(seat.joined) == self.has_the_keys);

        self.others
            .get(at.map_or(0, |at| at + 1))
            .map(|seat| seat.joined)
    }
}

pub fn called(player: Player) -> String {
    format!("Player {}", player.number())
}

fn runtime(source: laurus_runtime::Error) -> Error {
    Error::Runtime {
        source: Box::new(source),
    }
}

fn differs(before: &Scene, now: &Scene) -> Changed {
    let entities: BTreeSet<Id> = before
        .entities
        .keys()
        .chain(now.entities.keys())
        .filter(|id| before.entities.get(*id) != now.entities.get(*id))
        .cloned()
        .collect();

    Changed {
        entities,
        whole: before.whole != now.whole,
        ..Changed::default()
    }
}

fn stands_as_it_is_edited(stage: &mut Stage, document: &Document) -> Result<()> {
    stage.knows_the_prefabs(document.prefabs());

    if let Some(changed) = stage
        .written()
        .map(|before| differs(before, document.scene()))
    {
        stage.change(document.scene(), &changed).map_err(runtime)?;
    }

    for drawn in document.changed_pictures() {
        stage.shapes(&drawn.file, &drawn.heights);
    }

    for drafted in document.changed_figures() {
        stage
            .drafts_a_figure(&drafted.stands.file, Some(&drafted.says))
            .map_err(runtime)?;
    }

    for drafted in document.changed_materials() {
        stage.drafts_a_material(&drafted.stands.file, Some(drafted.says));
    }

    for drafted in document.changed_effects() {
        stage.drafts_an_effect(&drafted.stands.file, Some(drafted.says));
    }

    for drafted in document.changed_shared_values() {
        stage.drafts_shared_values(&drafted.stands.file, Some(drafted.says));
    }

    stage.holds_clips(&document.clips_held_over());

    Ok(())
}

fn joins(host: &Stage, network: NetworkChosen) -> Result<Game> {
    let mut game = Game::default();

    game.has_the_players_of(&host.game);

    if let Some(net) = host.game.world.get_resource::<Net>() {
        let net = Net::that_joins(net)
            .map_err(runtime)?
            .over(network.conditions());

        game.world.insert_resource(net);
    }

    Ok(game)
}

pub fn hosts(game: &mut Game) -> Result<()> {
    if !game.world.contains_resource::<Net>() {
        let net = Net::on_this_machine().map_err(runtime)?;

        game.world.insert_resource(net);
    }

    Ok(())
}

impl Other {
    fn stands(&self) -> bool {
        self.guest()
            .is_some_and(|guest| guest.stage().stands_still().is_some())
    }

    fn named(&self) -> String {
        match self.guest().map(Comes::of) {
            Some(Comes::Plays(player)) => called(player),
            _ => "one who joins".to_owned(),
        }
    }

    const fn guest(&self) -> Option<&Guest> {
        match &self.coming {
            Coming::IsAsked | Coming::Opens(_) => None,
            Coming::Is(guest) => Some(guest),
        }
    }

    const fn guest_mut(&mut self) -> Option<&mut Guest> {
        match &mut self.coming {
            Coming::IsAsked | Coming::Opens(_) => None,
            Coming::Is(guest) => Some(guest),
        }
    }

    fn has_its_voice(&mut self) {
        let Joined(number) = self.joined;
        let pitch = LOWEST_VOICE + HIGHER_BY * (number % VOICES_TOLD_APART) as f32;
        let speaks = self.speaks;

        if let Some(guest) = self.guest_mut() {
            let voice: Option<Arc<dyn Microphones>> =
                speaks.then(|| Arc::new(MadeUpMicrophones::pitched(pitch)) as Arc<_>);

            guest.stage_mut().speaks_with_a_made_up_voice(voice);
        }
    }

    fn says_goodbye(&mut self) {
        if let Some(guest) = self.guest_mut() {
            guest.stage_mut().gives_up_where_it_stands();
        }

        if let Some(net) = self.guest_mut().and_then(Guest::net_mut) {
            net.goes_over(NetworkConditions::NONE);
            net.goes_dead(Duration::ZERO);
            net.leaves();
        }
    }
}

impl Together {
    pub const fn is_anyone_there(&self) -> bool {
        !self.others.is_empty()
    }

    pub const fn has_the_keys(&self) -> Option<Joined> {
        self.has_the_keys
    }

    pub fn one_more_joins(&mut self) {
        if self.others.len() >= MOST_WHO_JOIN {
            return;
        }

        self.given += 1;
        self.others.push(Other {
            joined: Joined(self.given),
            coming: Coming::IsAsked,
            passed: Passed::default(),
            is_passed_to: false,
            speaks: false,
        });
    }

    pub fn whoever_is_asked_sets_out(
        &mut self,
        gpu: &Gpu,
        scene: &Path,
        folders: &Folders,
    ) -> Result<()> {
        while let Some(at) = self
            .others
            .iter()
            .position(|other| matches!(other.coming, Coming::IsAsked))
        {
            match Arriving::to(gpu, scene, folders) {
                Ok(arriving) => self.others[at].coming = Coming::Opens(arriving),

                Err(source) => {
                    self.others.remove(at);

                    return Err(runtime(source));
                }
            }
        }

        Ok(())
    }

    pub fn one_leaves(&mut self, joined: Joined) {
        for mut other in self.others.extract_if(.., |other| other.joined == joined) {
            other.says_goodbye();
            self.left.push(other);
        }

        self.has_the_keys = self.has_the_keys.filter(|has_them| *has_them != joined);
    }

    pub fn everyone_leaves(&mut self) {
        for mut other in self.others.drain(..) {
            other.says_goodbye();
            self.left.push(other);
        }

        self.has_the_keys = None;
    }

    pub fn lets_go_of_who_left(&mut self, mut desk: Option<&mut Desk>) {
        for mut other in self.left.drain(..) {
            if let Some(guest) = other.guest_mut() {
                guest.is_heard_no_more(desk.as_deref_mut());
            }
        }
    }

    pub fn has_the_keys_now(&mut self, joined: Option<Joined>) {
        self.has_the_keys = joined.filter(|joined| {
            self.others
                .iter()
                .any(|other| other.joined == *joined && other.guest().is_some())
        });
    }

    pub fn who_has_the_keys(&mut self) -> Option<&mut Guest> {
        let joined = self.has_the_keys?;

        self.others
            .iter_mut()
            .find(|other| other.joined == joined)
            .and_then(Other::guest_mut)
    }

    pub fn stages(&mut self) -> impl Iterator<Item = &mut Stage> {
        self.others
            .iter_mut()
            .filter_map(Other::guest_mut)
            .map(Guest::stage_mut)
    }

    pub fn standing(&self) -> Option<(String, &Stage)> {
        let other = self.others.iter().find(|other| other.stands())?;

        Some((other.named(), other.guest()?.stage()))
    }

    pub fn standing_mut(&mut self) -> Option<&mut Stage> {
        self.others
            .iter_mut()
            .find(|other| other.stands())
            .and_then(Other::guest_mut)
            .map(Guest::stage_mut)
    }

    pub fn halts_in_vain(&self) -> Vec<(Halt, String)> {
        self.others
            .iter()
            .filter_map(Other::guest)
            .flat_map(|guest| guest.stage().halts_in_vain())
            .collect()
    }

    pub fn says(&self, network: NetworkChosen) -> Seats {
        let seat = |other: &Other| Seat {
            joined: other.joined,
            comes: other.guest().map_or(Comes::OpensTheScene, Comes::of),
            measured: other
                .guest()
                .and_then(Guest::net)
                .and_then(|net| net.measured().first().copied()),
            shown_in: NOWHERE,
            canvas: None,
            is_hovered: false,
            speaks: other.speaks,
        };

        Seats {
            others: self.others.iter().map(seat).collect(),
            has_the_keys: self.has_the_keys,
            network,
            hears_the_microphone: self.hears_the_microphone,
        }
    }

    pub fn whoever_is_ready_joins(
        &mut self,
        gpu: &Gpu,
        (host, document): (&mut Stage, &Document),
        network: NetworkChosen,
    ) -> Result<()> {
        let is_there = |other: &Other| match &other.coming {
            Coming::Opens(arriving) => arriving.is_there(),
            Coming::IsAsked | Coming::Is(_) => false,
        };

        while let Some(at) = self.others.iter().position(is_there) {
            let Other {
                joined,
                coming: Coming::Opens(mut arriving),
                passed,
                is_passed_to,
                speaks,
            } = self.others.remove(at)
            else {
                return Ok(());
            };
            let Some(stage) = arriving.take_the_stage() else {
                return Ok(());
            };
            let mut stage = stage.map_err(runtime)?;

            stands_as_it_is_edited(&mut stage, document)?;
            stage.halts_at(host.halts().to_vec());
            hosts(&mut host.game)?;

            let game = joins(host, network)?;
            let guest = Guest::plays(gpu, stage, host, game).map_err(runtime)?;

            let mut other = Other {
                joined,
                coming: Coming::Is(Box::new(guest)),
                passed,
                is_passed_to,
                speaks,
            };

            other.has_its_voice();
            self.others.insert(at, other);
        }

        Ok(())
    }

    pub fn follows_the_host_that_began_anew(
        &mut self,
        host: &mut Stage,
        network: NetworkChosen,
    ) -> Result<()> {
        if self.others.iter().all(|other| other.guest().is_none()) {
            return Ok(());
        }

        hosts(&mut host.game)?;

        for guest in self.others.iter_mut().filter_map(Other::guest_mut) {
            let game = joins(host, network)?;

            guest.begins_anew(host, game).map_err(runtime)?;
        }

        Ok(())
    }

    pub fn one_speaks(&mut self, joined: Joined, speaks: bool) {
        if let Some(other) = self.others.iter_mut().find(|other| other.joined == joined) {
            other.speaks = speaks;
            other.has_its_voice();
        }
    }

    pub const fn hears_the_microphone(&mut self, host: &mut Stage, hears: bool) {
        self.hears_the_microphone = hears;
        host.allows_the_microphone_while_made(hears);
    }

    pub fn goes_dead(&mut self, joined: Joined, lasts: Duration) {
        if let Some(net) = self
            .others
            .iter_mut()
            .find(|other| other.joined == joined)
            .and_then(Other::guest_mut)
            .and_then(Guest::net_mut)
        {
            net.goes_dead(lasts);
        }
    }

    pub fn goes_over(&mut self, network: NetworkChosen) {
        for net in self
            .others
            .iter_mut()
            .filter_map(Other::guest_mut)
            .filter_map(Guest::net_mut)
        {
            net.goes_over(network.conditions());
        }
    }

    pub fn stands_still(&mut self) {
        for other in self.others.iter_mut().filter(|other| other.is_passed_to) {
            other.is_passed_to = false;
            other.passed = Passed::default();

            if let Some(guest) = other.guest_mut() {
                guest.hears_nothing_held();
            }
        }
    }

    pub fn goes_on(&mut self, frame: Frame<'_>) -> Result<()> {
        let Frame {
            during,
            events,
            mut desk,
            seats,
            pixels_a_point,
            size,
            is_in_the_game,
            with_escape,
        } = frame;

        let stood_last = self
            .others
            .iter()
            .position(|other| Some(other.joined) == self.stood_last);

        for at in in_turn(self.others.len(), stood_last) {
            let other = &mut self.others[at];
            let has_the_keys = self.has_the_keys == Some(other.joined);
            let is_passed_to = has_the_keys && is_in_the_game;

            let was_passed_to = std::mem::replace(&mut other.is_passed_to, is_passed_to);

            let heard = other.passed.on(
                events,
                (is_passed_to || was_passed_to, with_escape),
                was_passed_to && !is_passed_to,
            );
            let shown_in = seats
                .others
                .iter()
                .find(|seat| seat.joined == other.joined)
                .map_or(NOWHERE, |seat| seat.shown_in);
            let Coming::Is(guest) = &mut other.coming else {
                continue;
            };
            let effort = Effort {
                lit: if has_the_keys {
                    guest.stage().lit()
                } else {
                    Lit::Rasterized
                },
                ..guest.stage().fixed_quality()
            };

            guest
                .goes_on(
                    during,
                    Has {
                        events: &heard,
                        shown_in: pixels_of(shown_in, pixels_a_point, size),
                        desk: desk.as_deref_mut(),
                        is_heard: has_the_keys,
                        effort,
                        one_frame_in: if has_the_keys {
                            1
                        } else {
                            ONE_FRAME_IN_WITHOUT_THE_KEYS
                        },
                    },
                )
                .map_err(runtime)?;

            if other.stands() {
                self.stood_last = Some(other.joined);

                break;
            }
        }

        Ok(())
    }

    pub fn takes_wishes(&mut self) -> Vec<(Joined, Wish)> {
        self.others
            .iter_mut()
            .filter(|other| !other.stands())
            .flat_map(|other| {
                let joined = other.joined;
                let wishes = match &mut other.coming {
                    Coming::IsAsked | Coming::Opens(_) => Vec::new(),
                    Coming::Is(guest) => guest.stage_mut().take_wishes(),
                };

                wishes.into_iter().map(move |wish| (joined, wish))
            })
            .collect()
    }

    pub fn says_it_could_not(&mut self, joined: Joined, wish: &Wish) {
        if let Some(guest) = self
            .others
            .iter_mut()
            .find(|other| other.joined == joined)
            .and_then(Other::guest_mut)
        {
            guest.stage_mut().says_it_could_not(wish);
        }
    }

    pub fn plays_another(&mut self, is_in_the_game: bool) -> Option<Another> {
        let guest = self.who_has_the_keys()?;

        Some(Another {
            holds_the_pointer: is_in_the_game && guest.holds_the_pointer(),
            rumbles: if is_in_the_game {
                guest.rumbles()
            } else {
                Rumble::default()
            },
            feels_motion: guest.feels_motion(),
            lit_as: guest.lit_as(),
        })
    }

    pub fn overlays(&self) -> Vec<Overlay<'_>> {
        self.others
            .iter()
            .filter_map(Other::guest)
            .flat_map(Guest::overlays)
            .collect()
    }

    pub fn glances(&self, since_the_last: Duration) -> Vec<Glance<'_>> {
        self.others
            .iter()
            .filter_map(Other::guest)
            .flat_map(|guest| guest.glances(since_the_last))
            .collect()
    }

    pub fn waits_for_all_they_see(&mut self, gpu: &Gpu) -> Result<()> {
        for guest in self.others.iter_mut().filter_map(Other::guest_mut) {
            guest.waits_for_all_it_sees(gpu).map_err(runtime)?;
        }

        Ok(())
    }

    pub fn is_awaited(&self) -> bool {
        self.others.iter().any(|other| {
            other
                .guest()
                .map_or(Comes::OpensTheScene, Comes::of)
                .is_on_the_way()
        })
    }
}

pub fn says_what_was_not_led(stage: &mut Stage, messages: &Messages) {
    for unled in stage.take_what_was_not_led() {
        messages.say(Level::WARN, unled.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::in_turn;

    #[test]
    fn whoever_stood_last_is_led_on_after_everyone_else() {
        let turns = |count, last| in_turn(count, last).collect::<Vec<_>>();

        assert_eq!(turns(3, None), [0, 1, 2]);
        assert_eq!(turns(3, Some(0)), [1, 2, 0]);
        assert_eq!(turns(3, Some(2)), [0, 1, 2]);
        assert!(turns(0, None).is_empty());
    }
}
