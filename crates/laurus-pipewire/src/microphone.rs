use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::Cursor,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};

use laurus_audio::{
    Microphone, MicrophoneNamed, MicrophoneStands, Microphones as OpensMicrophones, RATE,
};
use parking_lot::Mutex;
use pipewire::{
    channel,
    context::ContextRc,
    core::{CoreRc, PW_ID_CORE},
    keys,
    main_loop::MainLoopRc,
    properties::{PropertiesBox, properties},
    registry::GlobalObject,
    spa::{
        param::audio::{AudioFormat, AudioInfoRaw},
        pod::{Object, Pod, Value, serialize::PodSerializer},
        sys,
        utils::{Direction, dict::DictRef},
    },
    stream::{Stream, StreamFlags, StreamListener, StreamRc, StreamState},
    types::ObjectType,
};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::error::{Error, Result};

const HEARS_A_MICROPHONE: &str = "laurus-mic";
const FRAMES_AT_A_TIME: u32 = 480;
const SAMPLES_KEPT: usize = RATE as usize;
const A_SOURCE: &str = "Audio/Source";
const REMOTE: &str = "remote.name";
const ANSWERS_WITHIN: Duration = Duration::from_secs(1);

struct Stop;

pub struct Microphones {
    application: String,
    server: Option<String>,
}

#[derive(Default)]
struct Leaving {
    quit: Mutex<Option<channel::Sender<Stop>>>,
    is_over: AtomicBool,
}

struct Opened {
    samples: Consumer<f32>,
    stands: Arc<Mutex<MicrophoneStands>>,
    leaving: Arc<Leaving>,
    thread: Option<JoinHandle<()>>,
}

struct Refused;

struct Wanted {
    application: String,
    server: Option<String>,
    named: Option<String>,
    stands: Arc<Mutex<MicrophoneStands>>,
}

struct Capture {
    _listener: StreamListener<Producer<f32>>,
    _stream: StreamRc,
}

type There = Rc<RefCell<BTreeMap<u32, MicrophoneNamed>>>;

fn without_nulls(text: &str) -> String {
    text.replace('\0', "")
}

fn a_microphone(object: &GlobalObject<&DictRef>) -> Option<MicrophoneNamed> {
    let said = object
        .props
        .filter(|_| object.type_ == ObjectType::Node)
        .filter(|props| {
            props
                .get(*keys::MEDIA_CLASS)
                .is_some_and(|class| class.starts_with(A_SOURCE))
        })?;
    let name = said.get(*keys::NODE_NAME)?;

    Some(MicrophoneNamed {
        name: name.to_owned(),
        said: said
            .get(*keys::NODE_DESCRIPTION)
            .or_else(|| said.get(*keys::NODE_NICK))
            .unwrap_or(name)
            .to_owned(),
    })
}

fn spoken_to(main: &MainLoopRc, server: Option<&str>) -> Result<CoreRc> {
    let no_server = |source| Error::NoServer { source };

    let context = ContextRc::new(main, None).map_err(no_server)?;
    let server = server.map(|server| {
        let mut properties = PropertiesBox::new();

        properties.insert(REMOTE, server);
        properties
    });

    context.connect_rc(server).map_err(no_server)
}

fn form() -> Result<Vec<u8>> {
    let mut form = AudioInfoRaw::new();

    form.set_format(AudioFormat::F32LE);
    form.set_rate(RATE);
    form.set_channels(1);

    let object = Value::Object(Object {
        type_: sys::SPA_TYPE_OBJECT_Format,
        id: sys::SPA_PARAM_EnumFormat,
        properties: form.into(),
    });

    PodSerializer::serialize(Cursor::new(Vec::new()), &object)
        .map(|(written, _)| written.into_inner())
        .map_err(|_| Error::FormNotWritten)
}

fn hears(stream: &Stream, into: &mut Producer<f32>) {
    let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
    };
    let Some(data) = buffer.datas_mut().first_mut() else {
        return;
    };
    let (from, long) = (data.chunk().offset() as usize, data.chunk().size() as usize);

    let Some(bytes) = data
        .data()
        .and_then(|bytes| bytes.get(from..from.checked_add(long)?))
    else {
        return;
    };

    for sample in bytes.as_chunks::<4>().0 {
        into.push(f32::from_le_bytes(*sample)).ok();
    }
}

fn captures(
    core: &CoreRc,
    wanted: &Wanted,
    into: Producer<f32>,
    ends: impl Fn() + 'static,
) -> Result<Capture> {
    let no_stream = |source| Error::NoStream { source };
    let form = form()?;
    let stands = Arc::clone(&wanted.stands);

    let mut properties = properties! {
        *keys::MEDIA_TYPE => "Audio",
        *keys::MEDIA_CATEGORY => "Capture",
        *keys::MEDIA_ROLE => "Communication",
        *keys::NODE_NAME => format!("{}-microphone", wanted.application),
        *keys::NODE_LATENCY => format!("{FRAMES_AT_A_TIME}/{RATE}"),
    };

    if let Some(named) = &wanted.named {
        properties.insert(*keys::TARGET_OBJECT, named.as_str());
    }

    let stream = StreamRc::new(core.clone(), &wanted.application, properties).map_err(no_stream)?;
    let listener = stream
        .add_local_listener_with_user_data(into)
        .state_changed(move |_, _, was, is| {
            let now = match is {
                StreamState::Streaming | StreamState::Paused => MicrophoneStands::IsOpen,
                StreamState::Connecting => MicrophoneStands::IsOpening,

                StreamState::Error(_) | StreamState::Unconnected => {
                    if matches!(was, StreamState::Streaming | StreamState::Paused) {
                        MicrophoneStands::IsGone
                    } else {
                        MicrophoneStands::IsRefused
                    }
                }
            };

            if !stands.lock().is_amiss() {
                *stands.lock() = now;
            }

            if now.is_amiss() {
                ends();
            }
        })
        .process(hears)
        .register()
        .map_err(no_stream)?;

    stream
        .connect(
            Direction::Input,
            None,
            StreamFlags::AUTOCONNECT
                | StreamFlags::MAP_BUFFERS
                | StreamFlags::RT_PROCESS
                | StreamFlags::DONT_RECONNECT,
            &mut [Pod::from_bytes(&form).ok_or(Error::FormNotWritten)?],
        )
        .map_err(no_stream)?;

    Ok(Capture {
        _listener: listener,
        _stream: stream,
    })
}

fn heard_until_told(wanted: &Rc<Wanted>, leaving: &Leaving, into: Producer<f32>) -> Result<()> {
    let no_server = |source| Error::NoServer { source };

    let main = MainLoopRc::new(None).map_err(no_server)?;
    let core = spoken_to(&main, wanted.server.as_deref())?;
    let registry = core.get_registry_rc().map_err(no_server)?;

    let (sender, receiver) = channel::channel();
    let stops = main.clone();

    let _stopped = receiver.attach(main.loop_(), move |Stop| stops.quit());

    *leaving.quit.lock() = Some(sender);

    if leaving.is_over.load(Ordering::SeqCst) {
        return Ok(());
    }

    let there = There::default();
    let (met, left) = (there.clone(), there.clone());
    let (unplugged, quits) = (Rc::clone(wanted), main.clone());

    let _meeting = registry
        .add_listener_local()
        .global(move |object| {
            if let Some(microphone) = a_microphone(object) {
                met.borrow_mut().insert(object.id, microphone);
            }
        })
        .global_remove(move |id| {
            let Some(gone) = left.borrow_mut().remove(&id) else {
                return;
            };

            if unplugged.named.as_ref() == Some(&gone.name) || left.borrow().is_empty() {
                *unplugged.stands.lock() = MicrophoneStands::IsGone;
                quits.quit();
            }
        })
        .register();

    let capture = Rc::new(RefCell::new(None));
    let begun = Rc::clone(&capture);
    let into = RefCell::new(Some(into));
    let (asks, speaks, ends) = (Rc::clone(wanted), core.downgrade(), main.clone());
    let lost = (Rc::clone(wanted), main.clone());
    let asked = core.sync(0).map_err(no_server)?;

    let _answers = core
        .add_listener_local()
        .done(move |id, heard| {
            if id != PW_ID_CORE || heard != asked {
                return;
            }

            let amiss = if there.borrow().is_empty() {
                Some(MicrophoneStands::NoneIsThere)
            } else {
                asks.named
                    .as_ref()
                    .filter(|named| there.borrow().values().all(|one| one.name != **named))
                    .map(|_| MicrophoneStands::IsNotThere)
            };

            if let Some(amiss) = amiss {
                *asks.stands.lock() = amiss;
                ends.quit();

                return;
            }

            let (Some(core), Some(into)) = (speaks.upgrade(), into.borrow_mut().take()) else {
                return;
            };
            let quits = ends.clone();

            match captures(&core, &asks, into, move || quits.quit()) {
                Ok(capture) => *begun.borrow_mut() = Some(capture),

                Err(error) => {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "no microphone is heard"
                    );
                    *asks.stands.lock() = MicrophoneStands::IsRefused;
                    ends.quit();
                }
            }
        })
        .error(move |id, _, code, message| {
            tracing::warn!(id, code, message, "the sound server complains");

            if id == PW_ID_CORE {
                let (wanted, main) = &lost;

                *wanted.stands.lock() = MicrophoneStands::IsGone;
                main.quit();
            }
        })
        .register();

    main.run();
    capture.borrow_mut().take();
    leaving.quit.lock().take();

    Ok(())
}

fn those_there(server: Option<&str>) -> Result<Vec<MicrophoneNamed>> {
    let no_server = |source| Error::NoServer { source };

    let main = MainLoopRc::new(None).map_err(no_server)?;
    let core = spoken_to(&main, server)?;
    let registry = core.get_registry_rc().map_err(no_server)?;

    let there = There::default();
    let met = there.clone();

    let _meeting = registry
        .add_listener_local()
        .global(move |object| {
            if let Some(microphone) = a_microphone(object) {
                met.borrow_mut().insert(object.id, microphone);
            }
        })
        .register();

    let (answered, gives_up, lost) = (main.clone(), main.clone(), main.clone());
    let asked = core.sync(0).map_err(no_server)?;

    let _answers = core
        .add_listener_local()
        .done(move |id, heard| {
            if id == PW_ID_CORE && heard == asked {
                answered.quit();
            }
        })
        .error(move |_, _, _, _| lost.quit())
        .register();
    let waits = main.loop_().add_timer(move |_| gives_up.quit());

    waits
        .update_timer(Some(ANSWERS_WITHIN), None)
        .into_result()
        .ok();
    main.run();

    let there = there.borrow().values().cloned().collect();

    Ok(there)
}

impl Microphones {
    pub fn of(application: &str, server: Option<&str>) -> Self {
        Self {
            application: without_nulls(application),
            server: server.map(without_nulls),
        }
    }
}

impl OpensMicrophones for Microphones {
    fn there(&self) -> Vec<MicrophoneNamed> {
        pipewire::init();

        those_there(self.server.as_deref()).unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "which microphones there are is not known"
            );

            Vec::new()
        })
    }

    fn opens(&self, named: Option<&str>) -> Box<dyn Microphone> {
        let (into, samples) = RingBuffer::new(SAMPLES_KEPT);
        let stands = Arc::new(Mutex::new(MicrophoneStands::IsOpening));
        let leaving = Arc::new(Leaving::default());

        let (application, server) = (self.application.clone(), self.server.clone());
        let (named, told) = (named.map(without_nulls), Arc::clone(&stands));
        let leaves = Arc::clone(&leaving);

        let listens = move || {
            pipewire::init();

            let wanted = Rc::new(Wanted {
                application,
                server,
                named,
                stands: told,
            });

            if let Err(error) = heard_until_told(&wanted, &leaves, into) {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "no microphone is heard"
                );
                *wanted.stands.lock() = MicrophoneStands::NoServer;
            }
        };

        match Builder::new()
            .name(HEARS_A_MICROPHONE.to_owned())
            .spawn(listens)
        {
            Ok(thread) => Box::new(Opened {
                samples,
                stands,
                leaving,
                thread: Some(thread),
            }),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "no thread could be started for a microphone"
                );

                Box::new(Refused)
            }
        }
    }
}

impl Microphone for Refused {
    fn stands(&self) -> MicrophoneStands {
        MicrophoneStands::IsRefused
    }

    fn hears(&mut self, _: Duration, _: &mut Vec<f32>) {}
}

impl Microphone for Opened {
    fn stands(&self) -> MicrophoneStands {
        *self.stands.lock()
    }

    fn hears(&mut self, _: Duration, into: &mut Vec<f32>) {
        while let Ok(sample) = self.samples.pop() {
            into.push(sample);
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.leaving.is_over.store(true, Ordering::SeqCst);

        if let Some(quit) = self.leaving.quit.lock().take() {
            quit.send(Stop).ok();
        }

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}
