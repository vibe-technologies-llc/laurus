use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::Cursor,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread::{Builder, JoinHandle},
    time::{Duration, Instant},
};

use laurus_audio::{Mixer, RATE, Speakers};
use parking_lot::Mutex;
use pipewire::{
    channel,
    context::ContextRc,
    core::{CoreRc, PW_ID_CORE},
    device::{Device, DeviceChangeMask, DeviceListener},
    keys,
    main_loop::MainLoopRc,
    metadata::{Metadata, MetadataListener},
    node::{Node, NodeChangeMask, NodeListener},
    properties::{PropertiesBox, properties},
    registry::{GlobalObject, RegistryRc},
    spa::{
        param::{
            ParamType,
            audio::{AudioFormat, AudioInfoRaw, MAX_CHANNELS},
        },
        pod::{Object, Pod, Value, serialize::PodSerializer},
        sys,
        utils::{Direction, dict::DictRef},
    },
    stream::{Stream, StreamFlags, StreamListener, StreamRc},
    types::ObjectType,
};

use crate::{
    error::{Error, Result},
    speakers::{POSITION, channel_of, described},
    ways::{Link, Ways},
    worn::{Devices, Outlet, Route, says_it_is_worn},
};

const PLAYS_SOUND: &str = "laurus-sound";
const FRAMES_AT_A_TIME: u32 = 512;
const TRIES_AGAIN_AFTER: Duration = Duration::from_secs(2);
const DEFAULTS: &str = "default";
const DEFAULT_SINK: &str = "default.audio.sink";
const A_SINK: &str = "Audio/Sink";
const A_DEVICE: &str = "Audio/Device";
const REMOTE: &str = "remote.name";

struct Stop;

#[derive(Default)]
struct Leaving {
    quit: Mutex<Option<channel::Sender<Stop>>>,
    is_over: AtomicBool,
}

pub struct Sink {
    stop: mpsc::Sender<Stop>,
    leaving: Arc<Leaving>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Clone)]
struct Wanted {
    application: String,
    server: Option<String>,
    fills: Fills,
}

#[derive(Clone)]
struct Fills {
    mixer: Arc<Mutex<Mixer>>,
    is_worn: Arc<AtomicBool>,
}

struct Playing {
    _listener: StreamListener<Fills>,
    stream: StreamRc,
}

struct Kept {
    _node: Node,
    _listener: NodeListener,
}

struct KeptDevice {
    _device: Device,
    _listener: DeviceListener,
}

struct Met {
    name: String,
    speakers: Option<Speakers>,
    is_worn: bool,
    outlet: Option<Outlet>,
}

#[derive(Default)]
struct Room {
    default: Option<String>,
    sinks: BTreeMap<u32, Met>,
    devices: Devices,
    nodes: BTreeMap<u32, Kept>,
    kept_devices: BTreeMap<u32, KeptDevice>,
    defaults: Option<(Metadata, MetadataListener)>,
    ways: Ways,
    led_to: Option<u32>,
    is_known: bool,
    sits_before: Option<Speakers>,
    playing: Option<Playing>,
}

#[derive(Clone)]
struct Player {
    wanted: Wanted,
    core: CoreRc,
    room: Rc<RefCell<Room>>,
}

fn is_named(props: Option<&DictRef>, key: &str) -> Option<String> {
    props?.get(key).map(str::to_owned)
}

fn name_in(value: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(value).ok()?;

    value.get("name")?.as_str().map(str::to_owned)
}

fn form_of(speakers: &Speakers) -> Result<Vec<u8>> {
    let mut form = AudioInfoRaw::new();
    let mut positions = [0; MAX_CHANNELS];

    for (position, seat) in positions.iter_mut().zip(speakers.seats()) {
        *position = channel_of(*seat);
    }

    form.set_format(AudioFormat::F32LE);
    form.set_rate(RATE);
    form.set_channels(speakers.count() as u32);
    form.set_position(positions);

    let object = Value::Object(Object {
        type_: sys::SPA_TYPE_OBJECT_Format,
        id: sys::SPA_PARAM_EnumFormat,
        properties: form.into(),
    });

    PodSerializer::serialize(Cursor::new(Vec::new()), &object)
        .map(|(written, _)| written.into_inner())
        .map_err(|_| Error::FormNotWritten)
}

fn fills(stream: &Stream, from: &Fills) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    let wanted = buffer.requested() as usize;
    let Some(data) = buffer.datas_mut().first_mut() else {
        return;
    };
    let began = Instant::now();
    let mut stride = 0;
    let mut filled = 0;

    if let Some(bytes) = data.data()
        && let Some(mut mixer) = from.mixer.try_lock()
    {
        mixer.is_worn(from.is_worn.load(Ordering::Relaxed));
        stride = mixer.bytes_of_a_frame();

        let room = bytes.len() / stride;
        let frames = if wanted == 0 { room } else { wanted.min(room) };

        filled = mixer.fill_bytes(&mut bytes[..frames * stride]);
        mixer.took(began.elapsed(), filled);
    }

    let chunk = data.chunk_mut();

    *chunk.offset_mut() = 0;
    *chunk.stride_mut() = stride as i32;
    *chunk.size_mut() = (filled * stride) as u32;
}

impl Room {
    fn default_sink(&self) -> Option<u32> {
        let default = self.default.as_ref()?;

        self.sinks
            .iter()
            .find(|(_, sink)| sink.name == *default)
            .map(|(id, _)| *id)
    }

    fn follows_its_links(&mut self) {
        let is_a_sink = |node| self.sinks.contains_key(&node);

        let led_to = self
            .playing
            .as_ref()
            .and_then(|playing| self.ways.newest_from(playing.stream.node_id(), is_a_sink));

        self.led_to = led_to.or(self.led_to.filter(|sink| self.sinks.contains_key(sink)));
    }

    fn heard_from(&self) -> Option<u32> {
        self.led_to.or_else(|| self.default_sink())
    }

    fn speakers(&self) -> Option<Speakers> {
        let sink = self.sinks.get(&self.heard_from()?)?;

        Some(sink.speakers.clone().unwrap_or_default())
    }

    fn is_worn(&self) -> Option<bool> {
        let along_the_way: Vec<&Met> = self
            .ways
            .onward_from(self.heard_from()?)
            .iter()
            .filter_map(|node| self.sinks.get(node))
            .collect();

        let is_told_by = along_the_way
            .iter()
            .find(|sink| sink.is_worn || sink.outlet.is_some());

        Some(is_told_by.is_some_and(|sink| {
            sink.is_worn
                || sink
                    .outlet
                    .is_some_and(|outlet| self.devices.end_on_a_head(outlet))
        }))
    }
}

impl Player {
    fn begun(&self, speakers: &Speakers) -> Result<Playing> {
        let no_stream = |source| Error::NoStream { source };
        let form = form_of(speakers)?;

        let stream = StreamRc::new(
            self.core.clone(),
            &self.wanted.application,
            properties! {
                *keys::MEDIA_TYPE => "Audio",
                *keys::MEDIA_CATEGORY => "Playback",
                *keys::MEDIA_ROLE => "Game",
                *keys::NODE_NAME => self.wanted.application.as_str(),
                *keys::NODE_LATENCY => format!("{FRAMES_AT_A_TIME}/{RATE}"),
            },
        )
        .map_err(no_stream)?;
        let listener = stream
            .add_local_listener_with_user_data(self.wanted.fills.clone())
            .process(|stream, from| fills(stream, from))
            .register()
            .map_err(no_stream)?;

        stream
            .connect(
                Direction::Output,
                None,
                StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS,
                &mut [Pod::from_bytes(&form).ok_or(Error::FormNotWritten)?],
            )
            .map_err(no_stream)?;

        Ok(Playing {
            _listener: listener,
            stream,
        })
    }

    fn follows_the_room(&self) {
        if !self.room.borrow().is_known {
            return;
        }

        self.room.borrow_mut().follows_its_links();

        let is_worn = self.room.borrow().is_worn();
        let speakers = self.room.borrow().speakers();

        if let Some(is_worn) = is_worn
            && self.wanted.fills.is_worn.swap(is_worn, Ordering::Relaxed) != is_worn
        {
            tracing::info!(is_worn, "sound is heard from another kind of sink");
        }

        let sits_before = self.room.borrow().sits_before.clone();

        if sits_before.is_some() && (speakers.is_none() || sits_before == speakers) {
            return;
        }

        let speakers = speakers.unwrap_or_default();

        if let Some(playing) = self.room.borrow_mut().playing.take() {
            playing.stream.disconnect().ok();
        }

        self.wanted.fills.mixer.lock().sits_before(speakers.clone());

        match self.begun(&speakers) {
            Ok(playing) => {
                tracing::info!(speakers = ?speakers.seats(), "sound plays");
                self.room.borrow_mut().playing = Some(playing);
            }

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "nothing will be heard"
            ),
        }

        self.room.borrow_mut().sits_before = Some(speakers);
    }

    fn meets(&self, registry: &RegistryRc, object: &GlobalObject<&DictRef>) {
        match object.type_ {
            ObjectType::Node
                if is_named(object.props, *keys::MEDIA_CLASS).as_deref() == Some(A_SINK) =>
            {
                let Ok(node) = registry.bind::<Node, _>(object) else {
                    return;
                };
                let Some(name) = is_named(object.props, *keys::NODE_NAME) else {
                    return;
                };
                let (id, player) = (object.id, self.clone());

                let listener = node
                    .add_listener_local()
                    .info(move |info| {
                        if !info.change_mask().contains(NodeChangeMask::PROPS) {
                            return;
                        }

                        let met = Met {
                            name: name.clone(),
                            speakers: is_named(info.props(), POSITION)
                                .and_then(|said| described(&said)),
                            is_worn: says_it_is_worn(info.props()),
                            outlet: Outlet::of(info.props()),
                        };

                        player.room.borrow_mut().sinks.insert(id, met);
                        player.follows_the_room();
                    })
                    .register();

                self.room.borrow_mut().nodes.insert(
                    id,
                    Kept {
                        _node: node,
                        _listener: listener,
                    },
                );
            }

            ObjectType::Device
                if is_named(object.props, *keys::MEDIA_CLASS).as_deref() == Some(A_DEVICE) =>
            {
                let Ok(device) = registry.bind::<Device, _>(object) else {
                    return;
                };
                let id = object.id;
                let (told, routed) = (self.clone(), self.clone());

                let listener = device
                    .add_listener_local()
                    .info(move |info| {
                        if info.change_mask().contains(DeviceChangeMask::PROPS) {
                            let is_worn = says_it_is_worn(info.props());

                            told.room.borrow_mut().devices.is(id, is_worn);
                            told.follows_the_room();
                        }
                    })
                    .param(move |_, _, _, _, param| {
                        if let Some(route) = param.and_then(Route::read) {
                            routed.room.borrow_mut().devices.goes_by(id, route);
                            routed.follows_the_room();
                        }
                    })
                    .register();

                device.subscribe_params(&[ParamType::Route]);
                self.room.borrow_mut().kept_devices.insert(
                    id,
                    KeptDevice {
                        _device: device,
                        _listener: listener,
                    },
                );
            }

            ObjectType::Link => {
                if let Some(link) = Link::of(object.props) {
                    self.room.borrow_mut().ways.opens(object.id, link);
                    self.follows_the_room();
                }
            }

            ObjectType::Metadata
                if is_named(object.props, "metadata.name").as_deref() == Some(DEFAULTS) =>
            {
                let Ok(defaults) = registry.bind::<Metadata, _>(object) else {
                    return;
                };
                let player = self.clone();

                let listener = defaults
                    .add_listener_local()
                    .property(move |subject, key, _, value| {
                        if subject == PW_ID_CORE && key == Some(DEFAULT_SINK) {
                            player.room.borrow_mut().default = value.and_then(name_in);
                            player.follows_the_room();
                        }

                        0
                    })
                    .register();

                self.room.borrow_mut().defaults = Some((defaults, listener));
            }

            _ => {}
        }
    }
}

fn played(wanted: &Wanted, leaving: &Leaving, said: &dyn Fn()) -> Result<()> {
    let no_server = |source| Error::NoServer { source };

    let main = MainLoopRc::new(None).map_err(no_server)?;
    let context = ContextRc::new(&main, None).map_err(no_server)?;

    let server = wanted.server.as_ref().map(|server| {
        let mut properties = PropertiesBox::new();

        properties.insert(REMOTE, server.as_str());
        properties
    });
    let core = context.connect_rc(server).map_err(no_server)?;
    let registry = core.get_registry_rc().map_err(no_server)?;

    let player = Player {
        wanted: wanted.clone(),
        core: core.clone(),
        room: Rc::default(),
    };

    let (sender, receiver) = channel::channel();
    let stops = main.clone();

    let _stopped = receiver.attach(main.loop_(), move |Stop| stops.quit());

    *leaving.quit.lock() = Some(sender);

    if leaving.is_over.load(Ordering::SeqCst) {
        return Ok(());
    }

    let met = player.clone();
    let introduces = registry.downgrade();
    let left = player.clone();

    let _meeting = registry
        .add_listener_local()
        .global(move |object| {
            if let Some(registry) = introduces.upgrade() {
                met.meets(&registry, object);
            }
        })
        .global_remove(move |id| {
            let kept = {
                let mut room = left.room.borrow_mut();

                room.sinks.remove(&id);
                room.devices.is_gone(id);
                room.ways.closes(id);
                room.led_to = room.led_to.filter(|sink| *sink != id);
                (room.nodes.remove(&id), room.kept_devices.remove(&id))
            };

            drop(kept);
        })
        .register();

    let known = player.clone();
    let asked_again = core.downgrade();
    let first = core.sync(0).map_err(no_server)?;
    let second = RefCell::new(None);
    let lost = main.clone();

    let _answers = core
        .add_listener_local()
        .done(move |id, heard| {
            if id != PW_ID_CORE {
                return;
            }

            if heard == first {
                *second.borrow_mut() = asked_again.upgrade().and_then(|core| core.sync(0).ok());
            } else if Some(heard) == *second.borrow() {
                known.room.borrow_mut().is_known = true;
                known.follows_the_room();
            }
        })
        .error(move |id, _, code, message| {
            tracing::warn!(id, code, message, "the sound server complains");

            if id == PW_ID_CORE {
                lost.quit();
            }
        })
        .register();

    said();
    main.run();

    let room = player.room.take();

    drop(room);
    leaving.quit.lock().take();

    Ok(())
}

fn without_nulls(text: &str) -> String {
    text.replace('\0', "")
}

impl Sink {
    pub fn open(application: &str, server: Option<&str>, mixer: Mixer) -> Result<Self> {
        let wanted = Wanted {
            application: without_nulls(application),
            server: server.map(without_nulls),
            fills: Fills {
                mixer: Arc::new(Mutex::new(mixer)),
                is_worn: Arc::default(),
            },
        };
        let leaving = Arc::new(Leaving::default());
        let leaves = leaving.clone();
        let (stop, stopped) = mpsc::channel();
        let (says, said) = mpsc::channel();

        let thread = Builder::new()
            .name(PLAYS_SOUND.to_owned())
            .spawn(move || plays_until_told(&wanted, &leaves, &stopped, &says))
            .map_err(|source| Error::NoThread { source })?;

        said.recv().unwrap_or(Err(Error::EndedAtOnce))?;

        Ok(Self {
            stop,
            leaving,
            thread: Some(thread),
        })
    }
}

fn plays_until_told(
    wanted: &Wanted,
    leaving: &Leaving,
    stopped: &Receiver<Stop>,
    says: &mpsc::Sender<Result<()>>,
) {
    pipewire::init();

    let begins = || {
        says.send(Ok(())).ok();
    };

    if let Err(error) = played(wanted, leaving, &begins) {
        says.send(Err(error)).ok();

        return;
    }

    while matches!(
        stopped.recv_timeout(TRIES_AGAIN_AFTER),
        Err(RecvTimeoutError::Timeout)
    ) {
        if played(wanted, leaving, &|| ()).is_ok() {
            tracing::info!("the sound server had gone and was spoken to again");
        }
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.leaving.is_over.store(true, Ordering::SeqCst);
        self.stop.send(Stop).ok();

        if let Some(quit) = self.leaving.quit.lock().take() {
            quit.send(Stop).ok();
        }

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}
