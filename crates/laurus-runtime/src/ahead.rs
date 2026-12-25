use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Controls;
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};

use crate::{
    course::{Kept, Wish, is_wished},
    error::{Error, Result},
    game::{Bound, Game},
    music::Carried,
    net::{
        Net, leaves_the_game,
        with_others::{Ended, WithOthers},
    },
    record::Record,
    saves::{PlayedBefore, time_played},
    talkover::Talkover,
};

pub mod readying;

const SCENE: &[(&str, Takes)] = &[("scene", Takes::Text)];
const HOW_READY: Gives = Gives::OrNothing(&Gives::Table(&[
    ("share", Gives::Number),
    ("is_ready", Gives::Flag),
    ("has_failed", Gives::Flag),
    ("why", Gives::OrNothing(&Gives::Text)),
]));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyNotReady {
    NoSuchScene,
    NotOpened,
    NoRoom,
    NotToBeHad,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HowReady {
    Coming { share: f32 },
    Ready,
    Failed(WhyNotReady),
}

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    scene: String,
    stands: HowReady,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Ahead(Option<Asked>);

impl WhyNotReady {
    const fn word(self) -> &'static str {
        match self {
            Self::NoSuchScene => "no-such-scene",
            Self::NotOpened => "not-opened",
            Self::NoRoom => "no-room",
            Self::NotToBeHad => "not-to-be-had",
        }
    }
}

impl From<&Error> for WhyNotReady {
    fn from(error: &Error) -> Self {
        match error {
            Error::NoSuchFile { .. } | Error::OutsideItsFolders { .. } => Self::NoSuchScene,
            Error::NoRoomToMakeReady => Self::NoRoom,
            _ => Self::NotOpened,
        }
    }
}

impl HowReady {
    pub fn failed(scene: &str, error: &Error) -> Self {
        tracing::error!(
            error = error as &dyn std::error::Error,
            scene,
            "a scene could not be made ready"
        );

        Self::Failed(error.into())
    }

    fn said(self) -> Said {
        let share = match self {
            Self::Coming { share } => share,
            Self::Ready => 1.0,
            Self::Failed(_) => 0.0,
        };
        let why = match self {
            Self::Failed(why) => Said::Text(why.word().to_owned()),
            Self::Coming { .. } | Self::Ready => Said::Nothing,
        };

        Said::Table(
            [
                ("share".to_owned(), Said::Number(share.into())),
                ("is_ready".to_owned(), Said::Flag(self == Self::Ready)),
                (
                    "has_failed".to_owned(),
                    Said::Flag(matches!(self, Self::Failed(_))),
                ),
                ("why".to_owned(), why),
            ]
            .into(),
        )
    }
}

impl Ahead {
    fn how(&self, scene: &str) -> Option<HowReady> {
        self.0
            .as_ref()
            .filter(|asked| asked.scene == scene)
            .map(|asked| asked.stands)
    }

    pub fn stands(world: &mut World, stands: HowReady) {
        if let Some(asked) = &mut world.resource_mut::<Self>().0
            && matches!(asked.stands, HowReady::Coming { .. })
        {
            asked.stands = stands;
        }
    }

    pub fn has_failed(world: &mut World, scene: &str, why: WhyNotReady) {
        if let Some(asked) = &mut world.resource_mut::<Self>().0
            && asked.scene == scene
        {
            asked.stands = HowReady::Failed(why);
        }
    }

    pub fn is_lost(world: &mut World, why: WhyNotReady) {
        if let Some(asked) = &mut world.resource_mut::<Self>().0 {
            asked.stands = HowReady::Failed(why);
        }
    }

    pub fn is_not_to_be_had(world: &mut World) {
        Self::stands(world, HowReady::Failed(WhyNotReady::NotToBeHad));
    }
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "make_ready",
        takes: SCENE,
        gives: Gives::Nothing,
        refuses: &[],
        says: "Begins to open another scene once the frame is done, while this one plays on, so that go_to goes over to it at once. One is made ready at a time: another takes its place, and the same asked for again changes nothing.",
        example: "make_ready(\"cellar.toml\");",
        does: |world, call| Ok(makes_ready(world, call.text(0)?)),
    },
    Verb {
        name: "how_ready",
        takes: SCENE,
        gives: HOW_READY,
        refuses: &[],
        says: "How far a scene asked for with make_ready is: its share from 0 to 1, whether it is ready, whether it failed and why (no-such-scene, not-opened, no-room or not-to-be-had). () where it was not asked for.",
        example: "let cellar = how_ready(\"cellar.toml\");\n\nif cellar != () && cellar.is_ready { go_to(\"cellar.toml\"); }",
        does: |world, call| {
            let how = world.resource::<Ahead>().how(call.text(0)?);

            Ok(how.map_or(Said::Nothing, HowReady::said))
        },
    },
    Verb {
        name: "let_scene_go",
        takes: SCENE,
        gives: Gives::Nothing,
        refuses: &[],
        says: "Lets a scene go that was asked for with make_ready, and the room it takes with it.",
        example: "let_scene_go(\"cellar.toml\");",
        does: lets_go,
    },
];

fn makes_ready(world: &mut World, scene: &str) -> Said {
    let is_asked_already = world.resource::<Ahead>().how(scene).is_some();
    let scene = scene.to_owned();

    if !is_asked_already
        && is_wished(
            world,
            Wish::MakeReady {
                scene: scene.clone(),
            },
        )
    {
        world.resource_mut::<Ahead>().0 = Some(Asked {
            scene,
            stands: HowReady::Coming { share: 0.0 },
        });
    }

    Said::Nothing
}

fn lets_go(world: &mut World, call: &Call<'_>) -> std::result::Result<Said, Refusal> {
    let is_asked = world.resource::<Ahead>().how(call.text(0)?).is_some();

    if is_asked && is_wished(world, Wish::LetSceneGo) {
        world.resource_mut::<Ahead>().0 = None;
    }

    Ok(Said::Nothing)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Meant {
    Wished(Wish),
    Joining,
    Following,
}

pub fn could_not_open(world: &mut World, meant: &Meant, error: &Error) {
    tracing::error!(
        error = error as &dyn std::error::Error,
        "a scene could not be opened, so the one that plays goes on"
    );

    match meant {
        Meant::Wished(Wish::GoTo { scene }) => Ahead::has_failed(world, scene, error.into()),
        Meant::Wished(_) => {}
        Meant::Joining => WithOthers::has_ended(world, Ended::NotOpened),

        Meant::Following => {
            leaves_the_game(world, Ended::NotOpened);
        }
    }
}

pub struct GoesAlong {
    players: Controls,
    talkover: Talkover,
    record: Record,
    with_others: WithOthers,
    shows_sketches: bool,
    kept: Kept,
    played_before: PlayedBefore,
    music: Option<Carried>,
    net: Option<Net>,
}

impl GoesAlong {
    pub fn out_of(before: &Game) -> Result<Self> {
        let net = before
            .world
            .get_resource::<Net>()
            .map(Net::goes_elsewhere)
            .transpose()?
            .flatten();

        Ok(Self::with(before, net))
    }

    pub(crate) fn after_the_host(before: &Game, net: Net) -> Self {
        Self::with(before, Some(net))
    }

    fn with(before: &Game, net: Option<Net>) -> Self {
        let world = &before.world;
        let mut players = Controls::default();

        players.keep_the_players_of(&world.resource::<Bound>().0);

        let mut talkover = Talkover::default();

        talkover.keeps_the_hushed_and_the_sides_of(world.resource::<Talkover>());

        Self {
            players,
            talkover,
            record: world.resource::<Record>().clone(),
            with_others: world.resource::<WithOthers>().clone(),
            shows_sketches: before.are_sketches_shown(),
            kept: world.resource::<Kept>().clone(),
            played_before: PlayedBefore(time_played(world)),
            music: Carried::out_of(world),
            net,
        }
    }

    #[must_use]
    pub fn without_its_music(self) -> Self {
        Self {
            music: None,
            ..self
        }
    }

    pub const fn carries_music(&self) -> bool {
        self.music.is_some()
    }

    pub const fn net(&self) -> Option<&Net> {
        self.net.as_ref()
    }

    pub const fn kept(&self) -> &Kept {
        &self.kept
    }

    pub const fn played_before(&self) -> PlayedBefore {
        self.played_before
    }

    pub fn goes_into(self, game: &mut Game) {
        game.shows_sketches(self.shows_sketches);

        let world = &mut game.world;

        world
            .resource_mut::<Bound>()
            .0
            .keep_the_players_of(&self.players);
        world
            .resource_mut::<Talkover>()
            .keeps_the_hushed_and_the_sides_of(&self.talkover);
        world.insert_resource(self.record);
        world.insert_resource(self.with_others);
        world.insert_resource(self.kept);
        world.insert_resource(self.played_before);

        if let Some(music) = self.music {
            world.insert_resource(music);
        }

        if let Some(net) = self.net {
            world.insert_resource(net);
        }
    }
}

#[cfg(test)]
mod tests;
