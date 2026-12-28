use std::{hint::black_box, mem, time::Duration};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    schedule::{
        IntoScheduleConfigs, LogLevel, MultiThreadedExecutor, Schedule, ScheduleBuildSettings,
        ScheduleConfigs, ScheduleLabel, SingleThreadedExecutor, SystemCondition, SystemSet,
        common_conditions::any_with_component,
    },
    system::ScheduleSystem,
    world::{Mut, World},
};
use laurus_core::span;
use laurus_input::{Context, Controls, Input};
use laurus_interface::{
    Alternative, Aside, Bar, Button, Choice, Drags, Eyepiece, Field, Follows, Interface, Keys,
    Label, Language, Panel, Picture, Pointer, Scrolls, Slider, Speech, Style, TakesIn, Tick, Wears,
    Words,
};
use laurus_physics::{
    Air, Basin, Basins, Boat, Body, Breaks, Cloth, Fluid, Forms, Gauge, Groundwork, Hinge,
    LaidForm, Opening, Physics, Pin, Rail, Rapids, Rivers, Rope, Rudder, Screw, Seating, Shard,
    Shores, Socket, Soft, Solid, Spring, Stirs, Touches, Tracks, Trodden, Vehicle, Walker, Weld,
    Wheel, basins_are_sounded_at_rest, boats_sail, bodies_are_told, bodies_move,
    bodies_take_their_places, fluids_push, groundwork_is_laid, growth_is_trodden, joints_break,
    joints_hold, limbs_follow, limbs_hold, loads_are_weighed, pieces_lean_on_walkers,
    rapids_are_sounded, rapids_are_sounded_at_rest, rivers_are_laid, shores_are_sounded,
    shores_are_sounded_at_rest, snow_is_trodden, soft_ones_give, thickets_stand, vehicles_drive,
    walkers_walk, waters_are_stirred, what_slept_finds_what_it_lay_on, what_slept_sleeps_on,
    winds_push,
};
use laurus_platform::{Event, Key};
use laurus_render::{Area, Reveal};
use laurus_scene::{
    Clock, Known, Moulding, Part, Profile, Registry, River, Row, Scene, Tide, Water,
    everything_stands, remembers_where_it_was,
};
use laurus_script::{
    Script, Scripting, Scripts, Verb, scripts_are_known, scripts_begin, scripts_each_frame,
    scripts_each_step, scripts_hear,
};

use crate::{
    ahead::{self, Ahead},
    along::grounds::lies_on_the_ground,
    askers::Askers,
    beheld::{self, Beheld, heard_while_it_is_made},
    behind::{
        Trailing, ViewsBehind,
        afoot::{Trails, a_view_trails},
        the_view_follows, the_view_is_chosen,
    },
    blocks::{blocks_are_known, blocks_take_shape},
    blown::wind_blows_on_bodies,
    breaking::{
        flat::{FlatCuttings, flat_pieces_are_formed},
        pieces_go, things_break, vessels_drain, what_breaks_at_rest_waits_longer,
    },
    brought::{self, what_is_let_go_goes},
    cables::{
        self, Cable, cables_feel_a_step, cables_hang, parted_ropes_let_go,
        ropes_to_climb_are_known, what_crosses_goes_on,
    },
    carried::{Bearing, Carried, ViewMoves, a_view_is_borne, a_view_is_carried},
    choices,
    cloths::{Blows, Weaves, cloths_feel_a_step, cloths_hang},
    companions::{Companions, others_take_who_is_theirs, whoever_is_someone_may_play},
    console::{LineAsked, Lines, lines_are_run},
    course::{self, FillsTheScreen, Kept, Wished},
    cutscenes::{
        self, Act, AtTheScreen, CUTSCENE, Cue, Cutscene, Dolly, Lane, Line, Prompt, Rollings, Shot,
        cutscenes_are_known, cutscenes_go_on, in_a_cutscene, scripts_hear_what_is_over,
    },
    day::day_goes_on,
    decals::{self, marks_go},
    driving::{
        self, DRIVING, getting_in_is_passed_over_where_no_seat_is_in_reach, people_get_in_and_out,
        the_driver_drives, the_driver_feels_the_road, wheels_turn,
    },
    eased_fields::{self, fields_ease},
    error::{Error, Result},
    figures,
    films::{self, Video},
    flooding::{self, water_goes_on},
    heading::{
        Heads, figures_are_turned_round_the_way_they_head, sprites_are_mirrored_the_way_they_head,
        who_goes_is_headed_there,
    },
    hidden::{
        marks_are_known, what_is_told_to_goes, what_is_told_to_goes_in_a_frame,
        what_is_told_to_goes_in_a_step,
    },
    holdings::{Holding, Holdings},
    interface::{
        self, CARRIES, Chosen, Easing, Following, Gesture, Gestures, Going, INTERFACE, KEYBOARD,
        Keyboard, LastPress, OPENED, PAGES, Pointing, Strokes, Unseen, Wishes, among_buttons,
        among_pages, on_the_keyboard, over_what_drags, the_interface_eases, the_interface_follows,
        the_interface_hears, while_something_is_open,
    },
    jolts::{self, Jolts},
    late::{self, LateFrames},
    lights::{self, Lights},
    lips::{Faces, Lips},
    minds::{self, Intent, Mind, Minds, Turn, Turned, minds_are_heard, minds_think},
    models::broken::Cuttings,
    motion::{
        self, Foot, Gait, Gaze, GoesOnAlone, Grip, HeldAt, Landing, Latecomers, Mark, Matchings,
        Morph, Motion, Over, Reach, Repertoire, Rigs, Space, State, Swing, Value, Way, Worn,
        a_step_opens_ways, landings_are_felt, landings_are_led, motions_go_on, motions_hold_still,
        strides_are_taken, swings_feel_a_step, ways_were_opened,
    },
    music::{self, HeardOfMusic, Layer, Music, music_goes_on_unheard, scripts_hear_the_beat},
    navigation::{
        self, Crossing, Footing, Footings, Headings, Navigates, Navigation, RestingRopes,
        agents_go, ropes_at_rest_are_known, tiles_are_laid,
    },
    net::{
        self, Shared,
        leading::{
            Led, StepsOfEach, scripts_lead_who_plays_here, who_is_led_goes, who_plays_here_wishes,
        },
        riding::{LeftSitting, who_joined_rides},
        righting::{Taken, who_is_put_right_is_eased, who_is_put_right_stands_again},
        what_is_told_is_shown,
        with_others::{self, WithOthers},
    },
    outline::Outline,
    panning::{self, Pans, views_go_where_whom_they_follow_jumped, views_pan},
    parallax::{Layers, layers_come_back},
    particles::{
        self, KnownEffects, TriedOut, effects_begin, effects_go_on, effects_hold_still,
        particles_begin, particles_hold_still, particles_let_go,
    },
    person::{
        CrouchStays, ON_FOOT, Person, a_person_walks_where_asked, eyes_go_down_and_up,
        eyes_look_around, on_foot, the_seat_is_taken_or_left, who_is_played_takes_the_seat,
    },
    players::{self, WhoPlayed, players_come_and_go},
    prefabs::PrefabFiles,
    preferences::Volumes,
    program::STAMP,
    project_tables::{self, ProjectTables},
    ragdolls::{
        self, Bone, Ragdoll, figures_are_glimpsed, figures_go_limp, limp_figures_are_posed,
        limp_figures_lie_and_rise, reaches_are_measured, who_is_played_rises,
        widest_limbs_are_forgotten, wind_blows_on_limbs,
    },
    record::{self, Record},
    regions::{self, AlsoLooked, Faded, LooksBeside, LooksFrom, Regions, far_regions_fade},
    rehearsal::tape::a_deck_takes,
    rumble::{Rumbling, rumbles_wear_off},
    saves::Saves,
    screen::{WINDOW, of_the_window},
    scripts::scripting,
    shared_values::{self, Sets, SharedValues},
    shelter::shelter_is_looked_for,
    sighting::{self, LookedThrough},
    sketches::{self, MAKING, Sketches, while_it_is_made},
    slowing::{self, Slowing, slows_by_now},
    softs::{soft_ones_are_shown, what_stays_stiff_is_told},
    sound::{
        Sound, ears::HasEars, engine::Engine, groups::SoundGroups, led, ring::Ring, storm::Storm,
        treatments::Treats, turns::Played, ways::GivesWay,
    },
    speech::{self, LastHeard, is_spoken_as_asked, scripts_hear_the_language},
    sprites::{
        self, Finished, TagsOfFiles, flipbooks_show, flipbooks_turn,
        scripts_hear_what_flipbooks_finished,
    },
    stage::{HeldByHand, what_is_held_stays_in_hand},
    stories::{
        self, Come, Picks, STORY, Shown as ShownOfStories, Stories, Story, StoryFiles, Voiced,
        in_a_story, stories_are_heard, stories_are_known, stories_are_shown, stories_are_voiced,
        stories_go_on, stories_hear,
    },
    systems::Tells,
    talkover::{self, HeardByOthers, TALKING, Talkover, while_one_talks},
    undrawn::follows_what_is_undrawn,
    verbs::{
        PointerHeldBy, SCRIPTED, VERBS, scripts_ask_what_blows_are_like, scripts_feel_what_touches,
    },
    voices::{self, hears_voices_in, voices_asked_for_in},
    walk::{FLYING, flying},
    weather::{self, Blown, lightning::Stormed, weather_goes_on},
};

pub(crate) const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);
const ALL_BUT_A_STEP: Duration = STEP.saturating_sub(Duration::from_nanos(1));
pub(crate) const MOST_STEPS_IN_A_FRAME: usize = 8;
pub(crate) const LONGEST_FRAME: Duration = Duration::from_millis(250);
const FASTEST_PACE: f32 = 100.0;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
pub enum Phase {
    Sense,
    Think,
    Move,
    Settle,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
pub enum Fixed {
    Decide,
    Step,
    Collide,
    Answer,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
struct BeforeAStep;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
struct Moving;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
struct Hanging;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
enum Limp {
    Falls,
    Lies,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, SystemSet)]
enum Scripted {
    Thinks,
    Decides,
    Answers,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, ScheduleLabel)]
enum Runs {
    Once,
    Frame,
    Fixed,
    Still,
    AtRest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Systems {
    InTurn,
    SideBySide,
}

impl Systems {
    pub const fn of_this_build() -> Self {
        if cfg!(debug_assertions) {
            Self::InTurn
        } else {
            Self::SideBySide
        }
    }

    fn are_run_by(self, schedule: &mut Schedule) {
        match self {
            Self::InTurn => schedule.set_executor(SingleThreadedExecutor::new()),
            Self::SideBySide => schedule.set_executor(MultiThreadedExecutor::new()),
        };
    }
}

fn scheduled(runs: Runs) -> Schedule {
    let mut schedule = Schedule::new(runs);

    Systems::of_this_build().are_run_by(&mut schedule);

    schedule
}

#[derive(Default, Resource)]
pub struct Bound(pub Controls);

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Asked(pub Input);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct Seat {
    pub watches: Option<Entity>,
    pub holds_the_pointer: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taped {
    pub passed: Duration,
    pub steps: Vec<Input>,
    pub frame: Input,
    pub pointing: Pointing,
    pub strokes: Strokes,
    pub crouch_stays: CrouchStays,
    pub unseen: Unseen,
    pub language: Option<Language>,
    pub voices: Option<Language>,
    pub led: Vec<StepsOfEach>,
    pub also_looked: AlsoLooked,
    pub looks_beside: LooksBeside,
    pub at_the_screen: AtTheScreen,
    pub lines: Vec<LineAsked>,
    pub record: Option<Record>,
    pub music: HeardOfMusic,
    pub ahead: Ahead,
    pub gestures: Gestures,
    pub is_one_step: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Resource)]
pub struct Revealed(pub Option<Reveal>);

pub trait Plugin: Send + Sync {
    fn plugged(&self, into: &mut Game) -> Result<()>;
}

pub struct Game {
    pub world: World,
    once: Schedule,
    frame: Schedule,
    fixed: Schedule,
    still: Schedule,
    at_rest: Schedule,
    pub(crate) left_over: Duration,
    tape: Option<Vec<Taped>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Goes {
    AsTimeSays(Duration),
    ByOneStep,
}

pub(crate) fn pace_within_bounds(pace: f32) -> f32 {
    pace.clamp(0.0, FASTEST_PACE)
}

pub fn asks_for_what_the_engine_hears(controls: &mut Controls) {
    controls
        .declare(WINDOW, of_the_window())
        .declare(MAKING, heard_while_it_is_made(while_it_is_made()))
        .declare(FLYING, flying())
        .declare(ON_FOOT, on_foot())
        .declare(DRIVING, driving::driving())
        .declare(TALKING, while_one_talks())
        .declare(CUTSCENE, in_a_cutscene())
        .declare(STORY, in_a_story())
        .declare(INTERFACE, among_buttons())
        .declare(PAGES, among_pages())
        .declare(CARRIES, over_what_drags())
        .declare(OPENED, while_something_is_open())
        .declare(KEYBOARD, on_the_keyboard())
        .declare(SCRIPTED, Context::default());
}

impl Default for Game {
    fn default() -> Self {
        black_box(STAMP);

        let mut world = World::new();

        marks_are_known(&mut world);

        let mut frame = scheduled(Runs::Frame);
        let mut fixed = scheduled(Runs::Fixed);
        let mut still = scheduled(Runs::Still);
        let mut at_rest = scheduled(Runs::AtRest);

        world.init_resource::<Known>();
        world.init_resource::<Clock>();
        world.init_resource::<Tide>();
        world.init_resource::<Bound>();

        let controls = &mut world.resource_mut::<Bound>().0;

        asks_for_what_the_engine_hears(controls);
        controls.enter(WINDOW);
        controls.enter(FLYING);
        controls.enter(SCRIPTED);

        world.init_resource::<Asked>();
        world.init_resource::<HeldByHand>();
        world.init_resource::<Seat>();
        world.init_resource::<LookedThrough>();
        world.init_resource::<Companions>();
        world.init_resource::<ViewsBehind>();
        world.init_resource::<Trailing>();
        world.init_resource::<Revealed>();
        world.init_resource::<Interface>();
        world.init_resource::<Pointing>();
        world.init_resource::<Strokes>();
        world.init_resource::<LastPress>();
        world.insert_resource(Keys(interface::keys_of));
        world.init_resource::<Keyboard>();
        world.init_resource::<Unseen>();
        world.init_resource::<Following>();
        world.init_resource::<Easing>();
        world.init_resource::<Going>();
        world.init_resource::<Chosen>();
        world.init_resource::<Wishes>();
        world.init_resource::<Speech>();
        world.init_resource::<LastHeard>();
        world.init_resource::<Volumes>();
        world.init_resource::<SoundGroups>();
        choices::are_known(&mut world);
        world.init_resource::<HeardOfMusic>();
        world.init_resource::<Played>();
        world.init_resource::<WhoPlayed>();
        world.init_resource::<Rumbling>();
        world.init_resource::<Lights>();
        world.init_resource::<SharedValues>();
        world.init_resource::<Slowing>();
        world.init_resource::<Jolts>();
        world.init_resource::<Sketches>();
        world.init_resource::<Lines>();
        world.init_resource::<CrouchStays>();
        world.init_resource::<ViewMoves>();
        world.init_resource::<Bearing>();
        world.init_resource::<Physics>();
        world.init_resource::<laurus_physics::Dangles>();
        world.init_resource::<Groundwork>();
        world.init_resource::<Stirs>();
        world.init_resource::<Trodden>();
        world.init_resource::<Tracks>();
        world.init_resource::<Shores>();
        world.init_resource::<Rapids>();
        world.init_resource::<Rivers>();
        world.init_resource::<Basins>();
        world.init_resource::<Touches>();
        world.init_resource::<Forms>();
        world.register_required_components_with::<Row, LaidForm>(|| LaidForm(None));
        world.register_required_components_with::<Profile, LaidForm>(|| LaidForm(None));
        world.register_required_components_with::<Moulding, LaidForm>(|| LaidForm(None));
        blocks_are_known(&mut world);
        world.init_resource::<Air>();
        world.init_resource::<Layers>();
        world.init_resource::<Regions>();
        world.init_resource::<LooksFrom>();
        world.init_resource::<AlsoLooked>();
        world.init_resource::<LooksBeside>();
        world.init_resource::<Led>();
        world.init_resource::<WithOthers>();
        world.init_resource::<Talkover>();
        world.init_resource::<Taken>();
        world.init_resource::<LeftSitting>();
        world.init_resource::<Faded>();
        world.init_resource::<Rigs>();
        world.init_resource::<Worn>();
        world.init_resource::<Faces>();
        world.init_resource::<Matchings>();
        world.init_resource::<Weaves>();
        world.init_resource::<Cuttings>();
        world.init_resource::<FlatCuttings>();
        world.init_resource::<Blows>();
        Askers::listen_in(&mut world);
        world.init_resource::<HeldAt>();
        world.init_resource::<GoesOnAlone>();
        world.init_resource::<TriedOut>();
        world.init_resource::<KnownEffects>();
        world.init_resource::<Navigation>();
        world.init_resource::<Footings>();
        world.init_resource::<Blown>();
        world.init_resource::<Stormed>();
        world.init_resource::<Headings>();
        world.init_resource::<RestingRopes>();
        world.init_resource::<Minds>();
        world.init_resource::<Rollings>();
        world.init_resource::<cutscenes::Over>();
        world.init_resource::<AtTheScreen>();
        world.init_resource::<Latecomers>();
        world.init_resource::<Turned>();
        world.init_resource::<StoryFiles>();
        world.init_resource::<ProjectTables>();
        world.init_resource::<TagsOfFiles>();
        world.init_resource::<Finished>();
        world.init_resource::<Stories>();
        world.init_resource::<Come>();
        world.init_resource::<Voiced>();
        world.init_resource::<ShownOfStories>();
        world.insert_resource(
            Registry::default()
                .with::<Solid>()
                .with::<Body>()
                .with::<Walker>()
                .with::<Navigates>()
                .with::<Crossing>()
                .with::<Footing>()
                .with::<Mind>()
                .with::<Intent>()
                .with::<Turn>()
                .with::<Hinge>()
                .with::<Rail>()
                .with::<Socket>()
                .with::<Weld>()
                .with::<Rope>()
                .with::<Spring>()
                .with::<Fluid>()
                .with::<Basin>()
                .with::<Opening>()
                .with::<Gauge>()
                .with::<Vehicle>()
                .with::<Wheel>()
                .with::<Boat>()
                .with::<Screw>()
                .with::<Rudder>()
                .with::<Seating>()
                .with::<Cloth>()
                .with::<Soft>()
                .with::<Cable>()
                .with::<Breaks>()
                .with::<Shard>()
                .with::<Pin>()
                .with::<Person>()
                .with::<Shared>()
                .with::<HeardByOthers>()
                .with::<Sets>()
                .with::<Trails>()
                .with::<Carried>()
                .with::<Pans>()
                .with::<Heads>()
                .with::<Outline>()
                .with::<Ragdoll>()
                .with::<Bone>()
                .with::<Script>()
                .with::<Sound>()
                .with::<GivesWay>()
                .with::<HasEars>()
                .with::<Ring>()
                .with::<Treats>()
                .with::<Engine>()
                .with::<Music>()
                .with::<Layer>()
                .with::<music::MeterChangePart>()
                .with::<Storm>()
                .with::<Video>()
                .with::<Motion>()
                .with::<Over>()
                .with::<Gait>()
                .with::<Space>()
                .with::<Repertoire>()
                .with::<State>()
                .with::<Way>()
                .with::<Value>()
                .with::<Gaze>()
                .with::<Reach>()
                .with::<Foot>()
                .with::<Landing>()
                .with::<Swing>()
                .with::<Morph>()
                .with::<Lips>()
                .with::<Mark>()
                .with::<Grip>()
                .with::<Panel>()
                .with::<Words>()
                .with::<Picture>()
                .with::<Eyepiece>()
                .with::<Bar>()
                .with::<Follows>()
                .with::<Label>()
                .with::<Button>()
                .with::<Tick>()
                .with::<Choice>()
                .with::<Alternative>()
                .with::<Aside>()
                .with::<Drags>()
                .with::<TakesIn>()
                .with::<Pointer>()
                .with::<Slider>()
                .with::<Field>()
                .with::<Scrolls>()
                .with::<Style>()
                .with::<Wears>()
                .with::<Cutscene>()
                .with::<Shot>()
                .with::<Dolly>()
                .with::<Act>()
                .with::<Cue>()
                .with::<Line>()
                .with::<Prompt>()
                .with::<Lane>()
                .with::<Story>(),
        );
        scripts_are_known(&mut world);
        world.init_resource::<Wished>();
        world.init_resource::<Ahead>();
        world.init_resource::<Kept>();
        world.init_resource::<LateFrames>();
        world.init_resource::<Beheld>();
        world.init_resource::<Record>();
        world.init_resource::<FillsTheScreen>();
        world.init_resource::<Saves>();
        world.init_resource::<Holdings>();
        world.resource_mut::<Scripts>().also_know(VERBS);
        world.resource_mut::<Scripts>().also_know(cables::VERBS);
        world.resource_mut::<Scripts>().also_know(brought::VERBS);
        world.resource_mut::<Scripts>().also_know(regions::VERBS);
        world.resource_mut::<Scripts>().also_know(players::VERBS);
        world.resource_mut::<Scripts>().also_know(lights::VERBS);
        world.resource_mut::<Scripts>().also_know(course::VERBS);
        world.resource_mut::<Scripts>().also_know(ahead::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(choices::VERBS_OF_SETTINGS);
        world
            .resource_mut::<Scripts>()
            .also_know(choices::VERBS_OF_ACTIONS);
        world.resource_mut::<Scripts>().also_know(late::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(shared_values::VERBS);
        world.resource_mut::<Scripts>().also_know(slowing::VERBS);
        world.resource_mut::<Scripts>().also_know(weather::VERBS);
        world.resource_mut::<Scripts>().also_know(jolts::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(eased_fields::VERBS);
        world.resource_mut::<Scripts>().also_know(sketches::VERBS);
        world.resource_mut::<Scripts>().also_know(beheld::VERBS);
        world.resource_mut::<Scripts>().also_know(record::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(project_tables::VERBS);
        world.resource_mut::<Scripts>().also_know(net::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(with_others::VERBS);
        world.resource_mut::<Scripts>().also_know(motion::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(motion::VERBS_OF_MORPHS);
        world
            .resource_mut::<Scripts>()
            .also_know(motion::VERBS_OF_LANDINGS);
        world.resource_mut::<Scripts>().also_know(figures::VERBS);
        world.resource_mut::<Scripts>().also_know(interface::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(interface::VERBS_OF_HANDLING);
        world.resource_mut::<Scripts>().also_know(speech::VERBS);
        world.resource_mut::<Scripts>().also_know(voices::VERBS);
        world.resource_mut::<Scripts>().also_know(talkover::VERBS);
        world.resource_mut::<Scripts>().also_know(films::VERBS);
        world.resource_mut::<Scripts>().also_know(led::VERBS);
        world.resource_mut::<Scripts>().also_know(cutscenes::VERBS);
        world.resource_mut::<Scripts>().also_know(panning::VERBS);
        world.resource_mut::<Scripts>().also_know(sighting::VERBS);
        world.resource_mut::<Scripts>().also_know(sprites::VERBS);
        world
            .resource_mut::<Scripts>()
            .also_know(sprites::PAINTING_VERBS);
        world.resource_mut::<Scripts>().also_know(particles::VERBS);
        world.resource_mut::<Scripts>().also_know(decals::VERBS);
        world.resource_mut::<Scripts>().also_know(driving::VERBS);
        world.resource_mut::<Scripts>().also_know(navigation::VERBS);
        world.resource_mut::<Scripts>().also_know(minds::VERBS);
        world.resource_mut::<Scripts>().also_know(stories::VERBS);
        world.resource_mut::<Scripts>().also_know(music::VERBS);
        world.resource_mut::<Scripts>().also_know(ragdolls::VERBS);
        world.resource_mut::<Scripts>().also_know(flooding::VERBS);
        frame.configure_sets(
            (
                Phase::Sense,
                Phase::Think,
                Scripted::Thinks,
                Phase::Move,
                Moving,
                Phase::Settle,
                Hanging,
            )
                .chain(),
        );
        fixed.configure_sets(
            (
                BeforeAStep,
                Fixed::Decide,
                Scripted::Decides,
                Fixed::Step,
                Limp::Falls,
                Fixed::Collide,
                Limp::Lies,
                Fixed::Answer,
                Scripted::Answers,
            )
                .chain(),
        );
        fixed.add_systems(
            (
                what_is_told_to_goes_in_a_step,
                what_breaks_at_rest_waits_longer,
                remembers_where_it_was,
                ways_were_opened,
            )
                .told()
                .chain()
                .in_set(BeforeAStep),
        );
        fixed.add_systems(
            what_is_told_to_goes
                .told()
                .after(Scripted::Decides)
                .before(Fixed::Step),
        );
        fixed.add_systems(
            (
                (
                    flat_pieces_are_formed.told(),
                    blocks_take_shape.told(),
                    bodies_take_their_places.told(),
                )
                    .chain(),
                thickets_stand,
                (
                    shores_are_sounded.told(),
                    rivers_are_laid.told(),
                    rapids_are_sounded.told(),
                    water_goes_on(),
                )
                    .chain(),
                joints_hold,
                (limbs_hold.told(), what_slept_finds_what_it_lay_on.told()).chain(),
                (
                    fluids_push.told(),
                    wind_blows_on_bodies.told(),
                    winds_push.told(),
                )
                    .chain(),
                vehicles_drive,
                boats_sail,
                (
                    what_slept_sleeps_on.told(),
                    bodies_are_told.told(),
                    soft_ones_give.told(),
                    bodies_move.told(),
                )
                    .chain(),
                limbs_follow,
                (
                    joints_break.told(),
                    parted_ropes_let_go.told(),
                    pieces_lean_on_walkers.told(),
                )
                    .chain(),
                (
                    landings_are_led.told(),
                    ropes_to_climb_are_known.told(),
                    walkers_walk.told(),
                    landings_are_felt.told(),
                )
                    .chain(),
                (who_is_led_goes, loads_are_weighed).chain(),
                (waters_are_stirred, growth_is_trodden, snow_is_trodden),
            )
                .told()
                .chain()
                .in_set(Fixed::Collide),
        );
        fixed.add_systems(
            (figures_go_limp, wind_blows_on_limbs)
                .told()
                .chain()
                .in_set(Limp::Falls),
        );
        fixed.add_systems(
            (
                limp_figures_lie_and_rise,
                things_break,
                pieces_go,
                vessels_drain,
                marks_go,
            )
                .told()
                .chain()
                .in_set(Limp::Lies),
        );
        fixed.add_systems(
            (
                others_take_who_is_theirs,
                stories_go_on,
                stories_are_voiced,
                (day_goes_on, fields_ease).told().chain(),
                cutscenes_go_on,
                weather_goes_on,
                people_get_in_and_out,
                who_joined_rides,
                who_is_played_rises,
                a_person_walks_where_asked,
                minds_think,
                agents_go,
                the_driver_drives,
                who_plays_here_wishes,
            )
                .told()
                .chain()
                .in_set(Fixed::Decide),
        );
        fixed.add_systems(flipbooks_turn.told().in_set(Fixed::Step));
        fixed.add_systems(
            (
                (ropes_at_rest_are_known.told(), tiles_are_laid.told()).chain(),
                (particles_let_go.told(), effects_go_on.told()).chain(),
                shelter_is_looked_for,
                cloths_feel_a_step,
                cables_feel_a_step,
                swings_feel_a_step,
                a_view_is_borne,
                strides_are_taken,
            )
                .told()
                .chain()
                .in_set(Fixed::Answer),
        );
        frame.add_systems(
            (
                rumbles_wear_off,
                the_seat_is_taken_or_left,
                the_view_is_chosen,
                the_interface_hears,
                stories_hear,
                eyes_look_around,
                eyes_go_down_and_up,
                who_goes_is_headed_there,
                sprites_are_mirrored_the_way_they_head,
                figures_are_turned_round_the_way_they_head,
                the_driver_feels_the_road,
            )
                .told()
                .chain()
                .in_set(Phase::Sense),
        );
        fixed.add_systems(
            (
                minds_are_heard,
                stories_are_heard,
                scripts_lead_who_plays_here,
                scripts_each_step,
                scripts_ask_what_blows_are_like,
            )
                .told()
                .chain()
                .in_set(Scripted::Decides),
        );
        fixed.add_systems(
            (
                scripts_feel_what_touches.told(),
                scripts_hear_what_flipbooks_finished.told(),
            )
                .chain()
                .in_set(Scripted::Answers),
        );
        fixed.add_systems(
            (
                what_is_told_to_goes.told(),
                a_step_opens_ways.told(),
                views_pan.told().run_if(any_with_component::<Pans>),
            )
                .chain()
                .after(Scripted::Answers),
        );
        frame.add_systems(
            (
                scripts_hear_the_language,
                scripts_begin,
                players_come_and_go,
                scripts_hear,
                music_goes_on_unheard,
                scripts_hear_what_is_over,
                scripts_hear_the_beat,
                scripts_each_frame,
            )
                .told()
                .chain()
                .in_set(Scripted::Thinks),
        );
        frame.add_systems(
            (
                flipbooks_show,
                what_is_told_is_shown,
                (
                    who_is_put_right_stands_again.told(),
                    what_is_held_stays_in_hand.told(),
                )
                    .chain(),
                (
                    everything_stands.told(),
                    blocks_take_shape.told(),
                    groundwork_is_laid.told().run_if(lies_on_the_ground),
                )
                    .chain(),
                (
                    cutscenes_are_known.told(),
                    stories_are_known.told(),
                    stories_are_shown.told(),
                )
                    .chain(),
                who_is_put_right_is_eased,
                (particles_begin.told(), effects_begin.told()).chain(),
                wheels_turn,
                the_view_follows,
                a_view_trails,
                (
                    a_view_is_carried.told(),
                    views_go_where_whom_they_follow_jumped
                        .told()
                        .run_if(any_with_component::<Pans>),
                )
                    .chain(),
                the_interface_follows,
                the_interface_eases,
                what_is_let_go_goes,
            )
                .told()
                .chain()
                .in_set(Phase::Settle),
        );
        frame.add_systems(
            (
                widest_limbs_are_forgotten,
                limp_figures_are_posed,
                motions_go_on,
                figures_are_glimpsed,
                reaches_are_measured,
            )
                .told()
                .chain()
                .in_set(Moving),
        );
        frame.add_systems(what_is_told_to_goes.told().before(Phase::Sense));
        frame.add_systems(
            what_is_told_to_goes_in_a_frame
                .told()
                .after(Scripted::Thinks)
                .before(Phase::Move),
        );
        frame.add_systems(
            (
                what_crosses_goes_on,
                cloths_hang,
                cables_hang,
                soft_ones_are_shown,
                what_stays_stiff_is_told,
            )
                .told()
                .chain()
                .in_set(Hanging),
        );
        still.add_systems(
            (
                waters_are_sounded_at_rest(),
                (
                    what_is_told_to_goes_in_a_frame,
                    motions_hold_still,
                    flipbooks_show,
                    everything_stands,
                    particles_begin,
                    effects_begin,
                    particles_hold_still,
                    effects_hold_still,
                    far_regions_fade,
                )
                    .told()
                    .chain(),
            )
                .chain(),
        );

        at_rest.add_systems(waters_are_sounded_at_rest());

        Self {
            world,
            once: scheduled(Runs::Once),
            frame,
            fixed,
            still,
            at_rest,
            left_over: Duration::ZERO,
            tape: None,
        }
    }
}

fn waters_are_sounded_at_rest() -> ScheduleConfigs<ScheduleSystem> {
    (
        blocks_take_shape.told(),
        groundwork_is_laid.told().run_if(
            any_with_component::<Foot>
                .or_else(any_with_component::<Water>)
                .or_else(any_with_component::<River>)
                .or_else(any_with_component::<Basin>)
                .or_else(lies_on_the_ground),
        ),
        rivers_are_laid.told(),
        (
            shores_are_sounded_at_rest.told(),
            rapids_are_sounded_at_rest.told(),
            basins_are_sounded_at_rest.told(),
        ),
    )
        .chain()
}

impl Game {
    pub(crate) fn empty() -> Self {
        Self {
            world: World::new(),
            once: scheduled(Runs::Once),
            frame: scheduled(Runs::Frame),
            fixed: scheduled(Runs::Fixed),
            still: scheduled(Runs::Still),
            at_rest: scheduled(Runs::AtRest),
            left_over: Duration::ZERO,
            tape: None,
        }
    }

    pub fn with(plugins: &[&dyn Plugin]) -> Result<Self> {
        let mut game = Self::default();

        for plugin in plugins {
            plugin.plugged(&mut game)?;
        }

        Ok(game)
    }

    pub fn once<M, N, S>(&mut self, systems: S) -> &mut Self
    where
        S: Tells<M>,
        S::Told: IntoScheduleConfigs<ScheduleSystem, N>,
    {
        self.once.add_systems(systems.told());
        self
    }

    pub fn every_frame<M, N, S>(&mut self, phase: Phase, systems: S) -> &mut Self
    where
        S: Tells<M>,
        S::Told: IntoScheduleConfigs<ScheduleSystem, N>,
    {
        let systems: ScheduleConfigs<ScheduleSystem> = systems.told().into_configs();

        self.frame.add_systems(systems.in_set(phase));
        self
    }

    pub fn every_step<M, N, S>(&mut self, phase: Fixed, systems: S) -> &mut Self
    where
        S: Tells<M>,
        S::Told: IntoScheduleConfigs<ScheduleSystem, N>,
    {
        let systems: ScheduleConfigs<ScheduleSystem> = systems.told().into_configs();

        self.fixed.add_systems(systems.in_set(phase));
        self
    }

    pub fn registry(&self) -> &Registry {
        self.world.resource()
    }

    pub(crate) fn prefab_files(&self) -> &PrefabFiles {
        self.world.resource()
    }

    pub fn part<T: Part>(&mut self) -> Result<&mut Self> {
        self.world
            .resource_mut::<Registry>()
            .register::<T>()
            .map_err(|source| Error::Registering { source })?;

        Ok(self)
    }

    pub fn holds<T: Holding>(&mut self) -> Result<&mut Self> {
        self.world.resource_mut::<Holdings>().register::<T>()?;

        Ok(self)
    }

    pub fn verbs(&mut self, verbs: &[Verb]) -> &mut Self {
        self.world.resource_mut::<Scripts>().also_know(verbs);
        self
    }

    pub fn scripting(&self) -> Scripting {
        scripting(self.registry(), self.world.resource())
    }

    pub fn has_the_players_of(&mut self, before: &Self) {
        self.world
            .resource_mut::<Bound>()
            .0
            .keep_the_players_of(&before.world.resource::<Bound>().0);
    }

    pub(crate) fn keeps_the_hushed_and_the_sides_of(&mut self, before: &Self) {
        self.world
            .resource_mut::<Talkover>()
            .keeps_the_hushed_and_the_sides_of(before.world.resource::<Talkover>());
    }

    pub fn has_what_was_kept_in(&mut self, before: &Self) {
        self.world
            .insert_resource(before.world.resource::<Kept>().clone());
    }

    pub fn why_no_longer_with_others(&self) -> Option<&'static str> {
        WithOthers::why_ended(&self.world)
    }

    pub fn has_the_network_of(&mut self, before: &Self) {
        self.world
            .insert_resource(before.world.resource::<WithOthers>().clone());
    }

    pub fn has_the_music_of(&mut self, before: &Self) {
        if let Some(carried) = music::Carried::out_of(&before.world) {
            self.world.insert_resource(carried);
        }
    }

    pub fn begin(&mut self, scene: &Scene) -> Result<()> {
        self.fill(scene)?;
        self.comes_to_life();
        self.advance(Duration::ZERO);

        Ok(())
    }

    pub(crate) fn fill(&mut self, scene: &Scene) -> Result<()> {
        self.world
            .resource_scope(|world, registry: Mut<'_, Registry>| scene.spawned(world, &registry))
            .map_err(|source| Error::Spawning { source })
    }

    pub(crate) fn comes_to_life(&mut self) {
        who_is_played_takes_the_seat(&mut self.world);
        whoever_is_someone_may_play(&mut self.world);
        self.world.resource_mut::<Record>().begins();
        self.once.run(&mut self.world);
    }

    pub(crate) fn stands_before_it_lives(&mut self) {
        let mut stands = Schedule::default();

        stands.add_systems(everything_stands.told());
        stands.run(&mut self.world);
    }

    pub(crate) fn stand(&mut self) {
        layers_come_back(&mut self.world);
        getting_in_is_passed_over_where_no_seat_is_in_reach(&mut self.world);

        let asked = self.world.resource_mut::<Bound>().0.since_the_last_frame();

        self.world.resource_mut::<Asked>().0 = asked;

        {
            let _stands = span("stand the scene still");

            self.still.run(&mut self.world);
        }

        self.world.clear_trackers();
    }

    pub(crate) fn sounds_its_shores_before_a_step(&mut self) {
        if self.world.resource::<Clock>().steps > 0 {
            return;
        }

        self.at_rest.run(&mut self.world);
    }

    pub fn hear(&mut self, events: &[Event], area: Area, spells: &dyn Fn(Key) -> Option<char>) {
        let events = &*choices::listens_on(&mut self.world, events);

        self.world.resource_mut::<Pointing>().hears(events, area);
        self.world.resource_mut::<Strokes>().hears(events, spells);
        self.world.resource_mut::<LastPress>().hears(events);

        for event in events {
            self.world.resource_mut::<Bound>().0.hear(event);
        }
    }

    pub fn advance(&mut self, passed: Duration) {
        self.goes(Goes::AsTimeSays(passed));
    }

    pub(crate) fn goes(&mut self, goes: Goes) {
        let passed = match goes {
            Goes::AsTimeSays(passed) => passed,
            Goes::ByOneStep => STEP,
        };

        layers_come_back(&mut self.world);
        net::hears(&mut self.world, passed);

        let taped = self.ran(
            goes,
            |game, _| {
                getting_in_is_passed_over_where_no_seat_is_in_reach(&mut game.world);
                net::asked_of_a_step(&mut game.world)
            },
            |game| {
                getting_in_is_passed_over_where_no_seat_is_in_reach(&mut game.world);
                net::asked_of_a_frame(&mut game.world, passed)
            },
        );

        net::tells(&mut self.world);
        a_deck_takes(&self.world, &taped);

        if let Some(tape) = &mut self.tape {
            let record = tape
                .is_empty()
                .then(|| self.world.resource::<Record>().as_it_began());

            tape.push(Taped { record, ..taped });
        }
    }

    pub fn replay(&mut self, taped: &Taped) {
        layers_come_back(&mut self.world);
        self.world.insert_resource(taped.pointing.clone());
        self.world.insert_resource(taped.strokes.clone());
        self.world.insert_resource(taped.crouch_stays);
        self.world.insert_resource(taped.also_looked.clone());
        self.world.insert_resource(taped.looks_beside.clone());
        self.world.insert_resource(taped.at_the_screen);
        self.world.insert_resource(taped.unseen.clone());
        self.world.insert_resource(taped.ahead.clone());
        music::is_as_on_the_tape(&mut self.world, &taped.music);

        for line in &taped.lines {
            self.world.resource_mut::<Lines>().asks(line.clone());
        }

        for ends in taped.gestures.made.iter().filter_map(Gesture::ends) {
            choices::ends_a_listening(&mut self.world, ends);
        }

        let picked_here = taped.gestures.made.iter().filter_map(Gesture::picks);

        for picked in picked_here.filter(|picked| picked.by.is_none()) {
            Picks::takes(&mut self.world, picked);
        }

        self.world.resource_mut::<Record>().is_kept_no_more();
        is_spoken_as_asked(&mut self.world, taped.language);
        hears_voices_in(&mut self.world, taped.voices);

        let goes = if taped.is_one_step {
            Goes::ByOneStep
        } else {
            Goes::AsTimeSays(taped.passed)
        };

        self.ran(
            goes,
            |game, step| {
                game.world.resource_mut::<Led>().steps =
                    taped.led.get(step).cloned().unwrap_or_default();
                taped.steps.get(step).cloned().unwrap_or_default()
            },
            |_| taped.frame.clone(),
        );
    }

    pub fn record(&mut self) {
        self.tape = Some(Vec::new());
    }

    pub fn recorded(&mut self) -> Vec<Taped> {
        self.tape.take().unwrap_or_default()
    }

    pub(crate) fn takes_what_was_recorded(&mut self) -> Vec<Taped> {
        self.tape.as_mut().map(mem::take).unwrap_or_default()
    }

    fn passed_in_a_frame(&mut self, really_passed: Duration) -> Duration {
        let clock = *self.world.resource::<Clock>();

        if clock.is_paused {
            return Duration::ZERO;
        }

        let passed = really_passed.min(LONGEST_FRAME);
        let slowed = slows_by_now(&mut self.world, passed);

        self.world.resource_mut::<Clock>().slowed = slowed;

        passed.mul_f32(pace_within_bounds(clock.pace) * slowed)
    }

    fn passed_in_one_step(&mut self) -> Duration {
        if self.world.resource::<Clock>().is_paused {
            return Duration::ZERO;
        }

        let slowed = slows_by_now(&mut self.world, STEP);

        self.world.resource_mut::<Clock>().slowed = slowed;
        self.left_over = Duration::ZERO;

        STEP
    }

    fn ran(
        &mut self,
        goes: Goes,
        mut asked_of_a_step: impl FnMut(&mut Self, usize) -> Input,
        asked_of_the_frame: impl FnOnce(&mut Self) -> Input,
    ) -> Taped {
        let music = music::is_told(&mut self.world);
        let is_pressed = self.world.resource::<Pointing>().has_pressed
            || self.world.resource::<Strokes>().has_something_asked();

        let (passed, really_passed) = match goes {
            Goes::AsTimeSays(really) => (self.passed_in_a_frame(really), really),
            Goes::ByOneStep => (self.passed_in_one_step(), STEP),
        };

        choices::a_frame_passes(&mut self.world, really_passed, is_pressed);

        let crouch_stays = *self.world.resource::<CrouchStays>();
        let also_looked = self.world.resource::<AlsoLooked>().clone();
        let looks_beside = self.world.resource::<LooksBeside>().clone();
        let at_the_screen = *self.world.resource::<AtTheScreen>();
        let ahead = self.world.resource::<Ahead>().clone();
        let mut steps = Vec::new();
        let mut led = Vec::new();

        sketches::a_frame_begins(&mut self.world);

        let lines = lines_are_run(&mut self.world);

        self.left_over += passed;
        self.world.resource_mut::<Clock>().passed = STEP;

        while steps.len() < MOST_STEPS_IN_A_FRAME
            && let Some(left) = self.left_over.checked_sub(STEP)
        {
            let asked = asked_of_a_step(self, steps.len());

            self.left_over = left;
            self.world.resource_mut::<Asked>().0 = asked.clone();
            choices::is_asked_of(&mut self.world, &asked);
            self.turns_the_tide();
            sketches::a_step_begins(&mut self.world);
            follows_what_is_undrawn(&mut self.world);

            {
                let _steps = span("take a fixed step");

                self.fixed.run(&mut self.world);
            }

            self.world.resource_mut::<Clock>().steps += 1;
            steps.push(asked);
            led.push(std::mem::take(&mut self.world.resource_mut::<Led>().steps));
        }

        let is_led_on = goes == Goes::ByOneStep && !passed.is_zero();

        self.left_over = if is_led_on {
            ALL_BUT_A_STEP
        } else {
            self.left_over.min(STEP)
        };

        let frame = asked_of_the_frame(self);
        let pointing = self.world.resource::<Pointing>().clone();
        let unseen = self.world.resource::<Unseen>().clone();
        let language = self.world.resource::<Speech>().asked();
        let voices = voices_asked_for_in(&self.world).asked;

        choices::is_asked_of(&mut self.world, &frame);

        let mut clock = self.world.resource_mut::<Clock>();

        clock.passed = passed;
        clock.passed_outside = really_passed;
        clock.since_the_start += passed;
        clock.frames += 1;
        clock.share_of_a_step = if is_led_on {
            1.0
        } else {
            self.left_over.div_duration_f32(STEP).min(1.0)
        };

        self.world.resource_mut::<Asked>().0 = frame.clone();
        self.turns_the_tide();
        sketches::a_frame_is_shown(&mut self.world);

        {
            let _follows = span("bring the game up to the frame");

            self.frame.run(&mut self.world);
        }

        PointerHeldBy::release_if_gone(&mut self.world);
        self.world.resource_mut::<Pointing>().has_moved = false;
        self.world.resource_mut::<Pointing>().has_pressed = false;
        self.world.resource_mut::<Pointing>().has_pressed_second = false;

        let strokes = self.world.resource_mut::<Strokes>().take_what_was_made();
        let gestures = self.world.get_resource_or_init::<Gestures>().take();

        self.world.clear_trackers();

        Taped {
            passed: really_passed,
            steps,
            frame,
            pointing,
            strokes,
            crouch_stays,
            unseen,
            language,
            voices,
            led,
            also_looked,
            looks_beside,
            at_the_screen,
            lines,
            record: None,
            music,
            ahead,
            gestures,
            is_one_step: goes == Goes::ByOneStep,
        }
    }

    fn turns_the_tide(&mut self) {
        let clock = *self.world.resource::<Clock>();

        self.world.resource_mut::<Tide>().follows(&clock, STEP);
    }

    pub fn runs_systems(&mut self, systems: Systems) {
        for schedule in [
            &mut self.once,
            &mut self.frame,
            &mut self.fixed,
            &mut self.still,
            &mut self.at_rest,
        ] {
            systems.are_run_by(schedule);
        }
    }

    pub fn has_one_order(&mut self) -> Result<()> {
        for schedule in [&mut self.once, &mut self.frame, &mut self.fixed] {
            schedule.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..ScheduleBuildSettings::default()
            });
            schedule
                .initialize(&mut self.world)
                .map_err(|source| Error::OrderLeftOpen {
                    source: Box::new(source),
                })?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy_ecs::{
        resource::Resource,
        system::{Query, Res, ResMut},
    };
    use laurus_input::{Context, Reads};
    use laurus_platform::{Event, Key, Press};
    use laurus_scene::{Clock, Id, Kind, Place, Registered, Scene, Standing, Written};
    use toml::Table;

    use super::{Asked, Bound, Fixed, Game, Goes, Phase, Plugin, STEP};
    use crate::error::{Error, Result};

    #[derive(Debug, Default, Resource)]
    struct Heard(Vec<(&'static str, Duration)>);

    struct Drifting;

    fn drifted(clock: Res<'_, Clock>, mut places: Query<'_, '_, &mut Place>) {
        for mut place in &mut places {
            place.at[0] += f64::from(clock.seconds());
        }
    }

    impl Plugin for Drifting {
        fn plugged(&self, into: &mut Game) -> Result<()> {
            into.every_step(Fixed::Step, drifted);

            Ok(())
        }
    }

    fn hearing(said: &'static str) -> impl Fn(Res<'_, Clock>, ResMut<'_, Heard>) {
        move |clock, mut heard| heard.0.push((said, clock.passed))
    }

    fn with_a_cart() -> Scene {
        Scene {
            entities: [(
                Id::new("cart").expect("an id"),
                Written::default().with(&Place::default()),
            )]
            .into(),
            ..Scene::default()
        }
    }

    #[test]
    fn every_field_of_a_part_arranged_in_groups_stands_in_one_of_them_once() {
        for part in Game::default().registry().parts() {
            let mut arranged: Vec<&str> = part
                .shown
                .iter()
                .flat_map(|group| group.fields)
                .map(|shown| shown.field)
                .collect();
            let mut fields: Vec<&str> = part.fields.iter().map(|field| field.name).collect();

            if arranged.is_empty() {
                continue;
            }

            arranged.sort_unstable();
            fields.sort_unstable();

            assert_eq!(arranged, fields, "{}", part.name);
        }
    }

    #[test]
    fn phases_run_in_their_order_and_steps_before_the_frame_that_shows_them() {
        let mut game = Game::default();

        game.world.init_resource::<Heard>();
        game.every_frame(Phase::Move, hearing("move"))
            .every_frame(Phase::Sense, hearing("sense"))
            .every_step(Fixed::Answer, hearing("answer"))
            .every_step(Fixed::Decide, hearing("decide"));
        game.advance(STEP * 2);

        let heard = &game.world.resource::<Heard>().0;

        assert_eq!(
            heard,
            &[
                ("decide", STEP),
                ("answer", STEP),
                ("decide", STEP),
                ("answer", STEP),
                ("sense", STEP * 2),
                ("move", STEP * 2),
            ]
        );
    }

    fn place_of_the_cart(game: &mut Game) -> f64 {
        let mut places = game.world.query::<&Place>();

        places
            .iter(&game.world)
            .map(|place| place.at[0])
            .next()
            .expect("the cart")
    }

    #[test]
    fn one_step_moves_what_moves_by_exactly_a_steps_way_however_long_the_frames_were() {
        for each in [Duration::from_millis(1), STEP, Duration::from_millis(137)] {
            let mut game = Game::with(&[&Drifting]).expect("a game");

            game.begin(&with_a_cart()).expect("a scene");

            for _ in 0..5 {
                game.advance(each);
            }

            let before = place_of_the_cart(&mut game);
            let clock = *game.world.resource::<Clock>();

            game.goes(Goes::ByOneStep);

            let led = *game.world.resource::<Clock>();
            let way = place_of_the_cart(&mut game) - before;

            assert!(
                (way - STEP.as_secs_f64()).abs() < 1e-7,
                "{way} after {each:?}"
            );
            assert_eq!(led.steps, clock.steps + 1);
            assert_eq!(led.since_the_start, clock.since_the_start + STEP);
            assert!((led.share_of_a_step - 1.0).abs() < f32::EPSILON);
            assert!(!led.is_paused);

            game.goes(Goes::ByOneStep);

            assert_eq!(game.world.resource::<Clock>().steps, clock.steps + 2);
        }
    }

    #[test]
    fn a_step_takes_no_notice_of_the_pace_of_the_game_and_keeps_its_pause() {
        let mut game = Game::with(&[&Drifting]).expect("a game");

        game.begin(&with_a_cart()).expect("a scene");
        game.world.resource_mut::<Clock>().pace = 0.25;
        game.goes(Goes::ByOneStep);

        assert_eq!(game.world.resource::<Clock>().steps, 1);

        game.advance(Duration::ZERO);

        assert_eq!(game.world.resource::<Clock>().steps, 1);

        game.world.resource_mut::<Clock>().is_paused = true;
        game.goes(Goes::ByOneStep);
        game.advance(STEP);

        assert_eq!(game.world.resource::<Clock>().steps, 1);
    }

    #[test]
    fn what_moves_by_steps_goes_as_far_however_long_the_frames_are() {
        let gone = |frames: u32, each: Duration| {
            let mut game = Game::with(&[&Drifting]).expect("a game");

            game.begin(&with_a_cart()).expect("a scene");

            for _ in 0..frames {
                game.advance(each);
            }

            let mut standing = game.world.query::<&Standing>();

            standing.single(&game.world).expect("the cart").at.x
        };

        let smooth = gone(200, Duration::from_millis(5));
        let rough = gone(20, Duration::from_millis(50));

        assert!((smooth - 1.0).abs() < 0.02, "{smooth}");
        assert!((smooth - rough).abs() < 0.02, "{smooth} {rough}");
    }

    #[test]
    fn a_game_paused_stands_still_and_a_slow_one_goes_slowly() {
        let mut game = Game::with(&[&Drifting]).expect("a game");
        let second = |game: &mut Game| {
            for _ in 0..100 {
                game.advance(Duration::from_millis(10));
            }

            game.world.resource::<Clock>().since_the_start.as_secs_f32()
        };

        game.world.resource_mut::<Clock>().is_paused = true;

        assert!(second(&mut game).abs() < 1e-3);

        *game.world.resource_mut::<Clock>() = Clock {
            pace: 0.25,
            ..Clock::default()
        };

        assert!((second(&mut game) - 0.25).abs() < 1e-3);
    }

    #[test]
    fn a_frame_that_took_for_ever_is_not_caught_up_with() {
        let mut game = Game::default();

        game.advance(Duration::from_secs(60));

        let clock = *game.world.resource::<Clock>();

        assert!(clock.steps <= 8, "{clock:?}");
        assert!(clock.share_of_a_step <= 1.0, "{clock:?}");
    }

    #[test]
    fn a_game_replayed_from_its_tape_ends_where_it_did_whatever_the_keys_are_bound_to() {
        struct Driven;

        fn drives(asked: Res<'_, Asked>, mut places: Query<'_, '_, &mut Place>) {
            for mut place in &mut places {
                place.at[0] += f64::from(asked.0.along("go"));
                place.at[1] += f64::from(u8::from(asked.0.pressed("hop")));
            }
        }

        impl Plugin for Driven {
            fn plugged(&self, into: &mut Game) -> Result<()> {
                into.every_step(Fixed::Decide, drives);

                let controls = &mut into.world.resource_mut::<Bound>().0;

                controls.declare(
                    "driving",
                    Context::default()
                        .with("go", Reads::between([Key::KeyA], [Key::KeyD]))
                        .with("hop", Reads::button([Key::Space])),
                );
                controls.enter("driving");

                Ok(())
            }
        }

        let begun = || {
            let mut game = Game::with(&[&Driven]).expect("a game");

            game.begin(&with_a_cart()).expect("a scene");
            game
        };
        let ends = |game: &mut Game| {
            let mut places = game.world.query::<&Place>();

            places.single(&game.world).expect("the cart").at
        };

        let mut played = begun();
        let mut replayed = begun();

        played.record();

        for frame in 0..40 {
            let event = |key, press| Event::Key { key, press };
            let controls = &mut played.world.resource_mut::<Bound>().0;

            match frame {
                3 => controls.hear(&event(Key::KeyD, Press::Pressed)),
                20 => controls.hear(&event(Key::KeyD, Press::Released)),

                9 | 15 => {
                    controls.hear(&event(Key::Space, Press::Pressed));
                    controls.hear(&event(Key::Space, Press::Released));
                }

                _ => {}
            }

            played.advance(Duration::from_millis(7 + frame % 5));
        }

        for taped in played.recorded() {
            replayed.replay(&taped);
        }

        let [played, replayed] = [ends(&mut played), ends(&mut replayed)];

        assert!(played[0] > 5.0, "{played:?}");
        assert!((played[1] - 2.0).abs() < 1e-9, "{played:?}");
        assert_eq!(played, replayed);
    }

    #[test]
    fn every_part_the_engine_plays_with_has_a_name_of_its_own() {
        let mut game = Game::default();

        let parts: Vec<Registered> = game.registry().parts().copied().collect();

        for part in &parts {
            let mut bearing = game.world.spawn_empty();

            part.put(&mut bearing, &Table::new())
                .expect("a part as it is unsaid");

            let borne: Vec<&str> = parts
                .iter()
                .filter(|other| other.is_in(bearing.as_readonly()))
                .map(|other| other.name)
                .collect();

            assert_eq!(borne, [part.name]);
        }

        for name in ["hinge", "rail", "slider", "socket"] {
            assert!(parts.iter().any(|part| part.name == name), "{name}");
        }
    }

    #[test]
    fn a_plugin_is_refused_a_part_by_a_name_the_engine_has() {
        laurus_scene::part! {
            "rail" => OfAFence says "A fence, for the tests of what a plugin may declare." {
                planks: f32 = 2.0, Kind::number(1.0, 9.0, ""), "How many planks it has.";
            }
        }

        struct Fencing;

        impl Plugin for Fencing {
            fn plugged(&self, into: &mut Game) -> Result<()> {
                into.part::<OfAFence>()?;

                Ok(())
            }
        }

        assert!(matches!(
            Game::with(&[&Fencing]),
            Err(Error::Registering {
                source: laurus_scene::Error::RegisteredTwice { part: "rail" }
            })
        ));
    }

    #[test]
    fn systems_that_may_run_either_way_round_are_refused() {
        let mut bare = Game::default();
        let mut sound = Game::with(&[&Drifting]).expect("a game");
        let mut open = Game::with(&[&Drifting, &Drifting]).expect("a game");

        assert!(bare.has_one_order().is_ok());
        assert!(sound.has_one_order().is_ok());
        assert!(matches!(
            open.has_one_order(),
            Err(Error::OrderLeftOpen { .. })
        ));
    }
}
