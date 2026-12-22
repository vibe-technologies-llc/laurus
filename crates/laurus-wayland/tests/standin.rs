use std::{
    collections::BTreeMap,
    os::unix::net::UnixStream,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use wayland_protocols::{
    wp::{
        tablet::zv2::server::{
            zwp_tablet_manager_v2::{self, ZwpTabletManagerV2},
            zwp_tablet_pad_group_v2::ZwpTabletPadGroupV2,
            zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
            zwp_tablet_pad_v2::ZwpTabletPadV2,
            zwp_tablet_seat_v2::ZwpTabletSeatV2,
            zwp_tablet_tool_v2::{Capability as Gives, Type, ZwpTabletToolV2},
            zwp_tablet_v2::ZwpTabletV2,
        },
        text_input::zv3::server::{
            zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
            zwp_text_input_v3::{self, ChangeCause, ZwpTextInputV3},
        },
    },
    xdg::shell::server::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    },
};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, Resource, WEnum,
    backend::{ClientData, GlobalId},
    protocol::{
        wl_compositor::{self, WlCompositor},
        wl_keyboard::WlKeyboard,
        wl_pointer::WlPointer,
        wl_region::WlRegion,
        wl_seat::{self, Capability, WlSeat},
        wl_surface::{self, WlSurface},
        wl_touch::WlTouch,
    },
};

const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(2);
const COMPOSITOR: u32 = 6;
const SHELL: u32 = 6;
const SEAT: u32 = 8;
const TABLETS: u32 = 1;
const INPUT_METHOD: u32 = 1;

type Deed = Box<dyn FnOnce(&mut Desk) + Send>;

pub struct StandIn {
    deeds: Option<Sender<Deed>>,
    running: Option<JoinHandle<()>>,
}

struct Nobody;

impl ClientData for Nobody {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeatNumber(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    ItBegins,
    ItEnds,
    Around { says: String, caret: i32, from: i32 },
    ChangedBy(ChangeCause),
}

pub struct Seated {
    global: GlobalId,
    pub are_released: bool,
    pub seats: Vec<WlSeat>,
    pub keyboards: Vec<WlKeyboard>,
    pub pointers: Vec<WlPointer>,
    pub tablets: Vec<ZwpTabletSeatV2>,
    pub inputs: Vec<ZwpTextInputV3>,
    asked: Vec<Said>,
    pub said: Vec<Said>,
}

pub struct Desk {
    display: DisplayHandle,
    pub surfaces: Vec<WlSurface>,
    pub toplevel: Option<XdgToplevel>,
    shell_surface: Option<XdgSurface>,
    pub seats: BTreeMap<SeatNumber, Seated>,
    pub moved_by: Option<(SeatNumber, u32)>,
    serial: u32,
}

pub struct OnTheTablet {
    pub tablet: ZwpTabletV2,
    pub tool: ZwpTabletToolV2,
}

impl StandIn {
    pub fn with_seats(count: u32) -> (Self, UnixStream) {
        let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");
        let (deeds, to_do) = channel();

        let running = thread::spawn(move || Desk::stands(theirs, count, &to_do));

        let stands_in = Self {
            deeds: Some(deeds),
            running: Some(running),
        };

        (stands_in, ours)
    }

    pub fn does<T: Send + 'static>(&self, deed: impl FnOnce(&mut Desk) -> T + Send + 'static) -> T {
        let (say, said) = channel();
        let deed: Deed = Box::new(move |desk| {
            say.send(deed(desk)).ok();
        });

        self.deeds
            .as_ref()
            .expect("it stands")
            .send(deed)
            .expect("it goes on");

        said.recv().expect("it was done")
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        self.deeds = None;

        if let Some(running) = self.running.take() {
            running.join().ok();
        }
    }
}

impl Desk {
    fn stands(client: UnixStream, seats: u32, deeds: &Receiver<Deed>) {
        let mut display = Display::<Self>::new().expect("a display");

        let mut handle = display.handle();

        handle.create_global::<Self, WlCompositor, ()>(COMPOSITOR, ());
        handle.create_global::<Self, XdgWmBase, ()>(SHELL, ());
        handle.create_global::<Self, ZwpTabletManagerV2, ()>(TABLETS, ());
        handle.create_global::<Self, ZwpTextInputManagerV3, ()>(INPUT_METHOD, ());

        let mut desk = Self {
            display: handle.clone(),
            surfaces: Vec::new(),
            toplevel: None,
            shell_surface: None,
            seats: BTreeMap::new(),
            moved_by: None,
            serial: 0,
        };

        for number in 1..=seats {
            desk.seat_comes(SeatNumber(number));
        }

        handle
            .insert_client(client, Arc::new(Nobody))
            .expect("a client");

        loop {
            display.dispatch_clients(&mut desk).expect("its clients");

            match deeds.recv_timeout(LOOKED_AGAIN_AFTER) {
                Ok(deed) => deed(&mut desk),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            }

            display.flush_clients().ok();
        }
    }

    pub fn seat_comes(&mut self, number: SeatNumber) {
        let global = self
            .display
            .create_global::<Self, WlSeat, SeatNumber>(SEAT, number);

        self.seats.insert(
            number,
            Seated {
                global,
                are_released: false,
                seats: Vec::new(),
                keyboards: Vec::new(),
                pointers: Vec::new(),
                tablets: Vec::new(),
                inputs: Vec::new(),
                asked: Vec::new(),
                said: Vec::new(),
            },
        );
    }

    pub fn seat_goes(&mut self, number: u32) {
        let global = self.seated(number).global.clone();

        self.display.remove_global::<Self>(global);
    }

    pub fn gives_the_keyboard(&mut self, number: u32) -> WlKeyboard {
        let (serial, surface) = (self.next(), self.surface());
        let keyboard = self
            .seated(number)
            .keyboards
            .last()
            .expect("a keyboard")
            .clone();

        keyboard.enter(serial, &surface, Vec::new());

        keyboard
    }

    pub fn points_at(&mut self, number: u32, x: f64, y: f64) -> WlPointer {
        let (serial, surface) = (self.next(), self.surface());
        let pointer = self
            .seated(number)
            .pointers
            .last()
            .expect("a pointer")
            .clone();

        pointer.enter(serial, &surface, x, y);
        pointer.frame();

        pointer
    }

    pub fn hears_what_is_typed(&mut self, number: u32) -> ZwpTextInputV3 {
        let surface = self.surface();
        let input = self
            .seated(number)
            .inputs
            .last()
            .expect("a text input")
            .clone();

        input.enter(&surface);

        input
    }

    pub const fn next(&mut self) -> u32 {
        self.serial += 1;
        self.serial
    }

    pub fn surface(&self) -> WlSurface {
        self.surfaces.first().expect("a surface").clone()
    }

    pub fn seated(&mut self, number: u32) -> &mut Seated {
        self.seats.get_mut(&SeatNumber(number)).expect("a seat")
    }

    pub fn lays_a_pen_down(&mut self, number: u32, is: Type) -> OnTheTablet {
        let display = self.display.clone();
        let seat = self
            .seated(number)
            .tablets
            .first()
            .expect("a seat with tablets")
            .clone();
        let client = seat.client().expect("a client");

        let tablet: ZwpTabletV2 = client
            .create_resource::<ZwpTabletV2, (), Self>(&display, seat.version(), ())
            .expect("a tablet");
        let tool: ZwpTabletToolV2 = client
            .create_resource::<ZwpTabletToolV2, (), Self>(&display, seat.version(), ())
            .expect("a tool");

        seat.tablet_added(&tablet);
        tablet.done();
        seat.tool_added(&tool);
        tool._type(is);
        tool.capability(Gives::Pressure);
        tool.capability(Gives::Tilt);
        tool.done();

        OnTheTablet { tablet, tool }
    }

    pub fn plugs_a_pad_in(&mut self, number: u32) -> ZwpTabletPadV2 {
        let display = self.display.clone();
        let seat = self
            .seated(number)
            .tablets
            .first()
            .expect("a seat with tablets")
            .clone();
        let client = seat.client().expect("a client");

        let pad: ZwpTabletPadV2 = client
            .create_resource::<ZwpTabletPadV2, (), Self>(&display, seat.version(), ())
            .expect("a pad");
        let group: ZwpTabletPadGroupV2 = client
            .create_resource::<ZwpTabletPadGroupV2, (), Self>(&display, seat.version(), ())
            .expect("a group");
        let ring: ZwpTabletPadRingV2 = client
            .create_resource::<ZwpTabletPadRingV2, (), Self>(&display, seat.version(), ())
            .expect("a ring");

        seat.pad_added(&pad);
        pad.group(&group);
        group.ring(&ring);
        group.done();
        pad.buttons(4);
        pad.done();

        pad
    }
}

impl GlobalDispatch<WlCompositor, ()> for Desk {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlCompositor>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl Dispatch<WlCompositor, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &WlCompositor,
        request: wl_compositor::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_compositor::Request::CreateSurface { id } => {
                desk.surfaces.push(init.init(id, ()));
            }

            wl_compositor::Request::CreateRegion { id } => {
                init.init(id, ());
            }

            _ => {}
        }
    }
}

impl Dispatch<WlSurface, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &WlSurface,
        request: wl_surface::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if matches!(request, wl_surface::Request::Commit)
            && let (Some(toplevel), Some(shell_surface)) =
                (desk.toplevel.clone(), desk.shell_surface.take())
        {
            let serial = desk.next();

            toplevel.configure(0, 0, Vec::new());
            shell_surface.configure(serial);
        }
    }
}

impl GlobalDispatch<XdgWmBase, ()> for Desk {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<XdgWmBase>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl Dispatch<XdgWmBase, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &XdgWmBase,
        request: xdg_wm_base::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let xdg_wm_base::Request::GetXdgSurface { id, .. } = request {
            desk.shell_surface = Some(init.init(id, ()));
        }
    }
}

impl Dispatch<XdgSurface, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &XdgSurface,
        request: xdg_surface::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let xdg_surface::Request::GetToplevel { id } = request {
            desk.toplevel = Some(init.init(id, ()));
        }
    }
}

impl Dispatch<XdgToplevel, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &XdgToplevel,
        request: xdg_toplevel::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let xdg_toplevel::Request::Move { seat, serial } = request {
            desk.moved_by = seat.data::<SeatNumber>().map(|seat| (*seat, serial));
        }
    }
}

impl GlobalDispatch<WlSeat, SeatNumber> for Desk {
    fn bind(
        desk: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlSeat>,
        number: &SeatNumber,
        init: &mut DataInit<'_, Self>,
    ) {
        let seat = init.init(resource, *number);

        seat.capabilities(Capability::Keyboard | Capability::Pointer);
        desk.seated(number.0).seats.push(seat);
    }
}

impl Dispatch<WlSeat, SeatNumber> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &WlSeat,
        request: wl_seat::Request,
        number: &SeatNumber,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let seated = desk.seated(number.0);

        match request {
            wl_seat::Request::GetKeyboard { id } => seated.keyboards.push(init.init(id, ())),
            wl_seat::Request::GetPointer { id } => seated.pointers.push(init.init(id, ())),

            wl_seat::Request::Release => seated.are_released = true,

            wl_seat::Request::GetTouch { id } => {
                init.init(id, ());
            }

            _ => {}
        }
    }
}

impl GlobalDispatch<ZwpTabletManagerV2, ()> for Desk {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<ZwpTabletManagerV2>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl Dispatch<ZwpTabletManagerV2, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &ZwpTabletManagerV2,
        request: zwp_tablet_manager_v2::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwp_tablet_manager_v2::Request::GetTabletSeat { tablet_seat, seat } = request {
            let tablets = init.init(tablet_seat, ());
            let number = seat.data::<SeatNumber>().expect("a seat of ours").0;

            desk.seated(number).tablets.push(tablets);
        }
    }
}

impl GlobalDispatch<ZwpTextInputManagerV3, ()> for Desk {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<ZwpTextInputManagerV3>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl Dispatch<ZwpTextInputManagerV3, ()> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &ZwpTextInputManagerV3,
        request: zwp_text_input_manager_v3::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwp_text_input_manager_v3::Request::GetTextInput { id, seat } = request {
            let number = *seat.data::<SeatNumber>().expect("a seat of ours");
            let input = init.init(id, number);

            desk.seated(number.0).inputs.push(input);
        }
    }
}

impl Dispatch<ZwpTextInputV3, SeatNumber> for Desk {
    fn request(
        desk: &mut Self,
        _: &Client,
        _: &ZwpTextInputV3,
        request: zwp_text_input_v3::Request,
        number: &SeatNumber,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let seated = desk.seated(number.0);

        match request {
            zwp_text_input_v3::Request::Enable => seated.asked.push(Said::ItBegins),
            zwp_text_input_v3::Request::Disable => seated.asked.push(Said::ItEnds),

            zwp_text_input_v3::Request::SetSurroundingText {
                text,
                cursor,
                anchor,
            } => seated.asked.push(Said::Around {
                says: text,
                caret: cursor,
                from: anchor,
            }),

            zwp_text_input_v3::Request::SetTextChangeCause {
                cause: WEnum::Value(cause),
            } => seated.asked.push(Said::ChangedBy(cause)),

            zwp_text_input_v3::Request::Commit => seated.said.append(&mut seated.asked),
            _ => {}
        }
    }
}

macro_rules! nothing_is_done_for {
    ($($resource:ty),+ $(,)?) => {
        $(
            impl Dispatch<$resource, ()> for Desk {
                fn request(
                    _: &mut Self,
                    _: &Client,
                    _: &$resource,
                    _: <$resource as Resource>::Request,
                    (): &(),
                    _: &DisplayHandle,
                    _: &mut DataInit<'_, Self>,
                ) {
                }
            }
        )+
    };
}

nothing_is_done_for! {
    WlRegion, WlKeyboard, WlPointer, WlTouch, ZwpTabletSeatV2, ZwpTabletV2, ZwpTabletToolV2, ZwpTabletPadV2, ZwpTabletPadGroupV2, ZwpTabletPadRingV2,
}
