use std::{
    num::NonZeroU32,
    time::{Duration, Instant},
};

use laurus_color::{ImageDescription, Luminances, Primaries, Transfer, Volume};
use laurus_platform::{Decorations, Extent, Request, Wait, Window as _};
use laurus_wayland::{Error, Undeclarable, Window};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_v1::WpColorManagementSurfaceV1,
    wp_color_manager_v1::WpColorManagerV1,
};

use crate::hosted::Compositor;

const WATCHED_FOR: Duration = Duration::from_millis(300);
const EACH_WAIT: Duration = Duration::from_millis(20);

fn request() -> Request {
    Request {
        title: "laurus colour test".to_owned(),
        application: "laurus.test".to_owned(),
        extent: Extent::new(
            NonZeroU32::new(640).expect("a width"),
            NonZeroU32::new(480).expect("a height"),
        ),
        least: None,
        fills_the_screen: false,
        screen: None,
        is_a_game: false,
        icon: Vec::new(),
        decorations: Decorations::ByTheCompositor,
        letters: None,
    }
}

fn hdr() -> ImageDescription {
    ImageDescription {
        primaries: Primaries::BT2020,
        transfer: Transfer::Pq,
        luminances: Luminances {
            minimum: 0.005,
            maximum: 10_000.0,
            reference: 203.0,
        },
        target: Some(Volume {
            primaries: Primaries::DISPLAY_P3,
            minimum: 0.01,
            maximum: 1000.0,
        }),
    }
}

fn the_compositor_still_answers(window: &mut Window) {
    let began = Instant::now();
    let mut seen = Vec::new();

    window.blank().expect("a blank picture");

    while began.elapsed() < WATCHED_FOR {
        window
            .pump(Wait::UpTo(EACH_WAIT), &mut seen)
            .expect("a connection the compositor has not ended");
    }
}

#[test]
fn a_window_knows_the_description_its_compositor_prefers() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let window = Window::open_over(compositor.connection(), &request()).expect("a window");
    let preferred = window.preferred();

    assert!(window.colour_is_managed());
    assert!(preferred.is_sound());
    assert_ne!(preferred, ImageDescription::UNDESCRIBED);
}

#[test]
fn declaring_what_the_compositor_prefers_is_accepted() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window = Window::open_over(compositor.connection(), &request()).expect("a window");

    let preferred = window.preferred();

    let declared = window.declare(&preferred);
    let again = window.declare(&preferred);

    assert!(declared.is_ok(), "{declared:?}");
    assert!(again.is_ok(), "{again:?}");

    the_compositor_still_answers(&mut window);
}

#[test]
fn declaring_wide_gamut_pixels_with_headroom_is_accepted() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window = Window::open_over(compositor.connection(), &request()).expect("a window");
    let linear = ImageDescription {
        transfer: Transfer::Linear,
        ..hdr()
    };
    let piecewise = ImageDescription {
        transfer: Transfer::Srgb,
        ..ImageDescription::UNDESCRIBED
    };

    for pixels in [hdr(), linear, piecewise, ImageDescription::UNDESCRIBED] {
        let declared = window.declare(&pixels);

        assert!(declared.is_ok(), "{pixels:?}: {declared:?}");

        the_compositor_still_answers(&mut window);
    }
}

#[test]
fn pixels_the_compositor_cannot_be_told_of_are_refused_and_the_window_lives() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window = Window::open_over(compositor.connection(), &request()).expect("a window");
    let upside_down = ImageDescription {
        luminances: Luminances {
            minimum: 500.0,
            maximum: 100.0,
            reference: 80.0,
        },
        ..ImageDescription::UNDESCRIBED
    };
    let a_hair_apart = ImageDescription {
        luminances: Luminances {
            minimum: 0.2,
            maximum: 0.4,
            reference: 0.3,
        },
        ..ImageDescription::UNDESCRIBED
    };

    let unsound = window.declare(&upside_down);
    let indistinct = window.declare(&a_hair_apart);

    assert!(
        matches!(
            unsound,
            Err(Error::Undeclarable {
                why: Undeclarable::Unsound
            })
        ),
        "{unsound:?}"
    );
    assert!(
        matches!(
            indistinct,
            Err(Error::Undeclarable {
                why: Undeclarable::LuminancesTooCloseToTellApart
            })
        ),
        "{indistinct:?}"
    );

    the_compositor_still_answers(&mut window);

    let declared = window.declare(&hdr());

    assert!(declared.is_ok(), "{declared:?}");

    the_compositor_still_answers(&mut window);
}

struct Intruder;

impl Dispatch<WlRegistry, GlobalListContents> for Intruder {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Intruder: ignore WpColorManagerV1);
delegate_noop!(Intruder: WpColorManagementSurfaceV1);

#[test]
fn a_second_colour_object_on_the_surface_ends_the_connection() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window = Window::open_over(compositor.connection(), &request()).expect("a window");

    let surface = window
        .presented_through()
        .downcast_ref::<WlSurface>()
        .expect("the surface the window is presented through")
        .clone();
    let connection = surface
        .backend()
        .upgrade()
        .map(Connection::from_backend)
        .expect("the window's connection");

    let (globals, mut queue) = registry_queue_init::<Intruder>(&connection).expect("the globals");

    let manager: WpColorManagerV1 = globals
        .bind(&queue.handle(), 1..=1, ())
        .expect("the colour manager");

    assert!(window.colour_is_managed());

    manager.get_surface(&surface, &queue.handle(), ());

    let intruded = queue.roundtrip(&mut Intruder);
    let after = window.pump(Wait::Not, &mut Vec::new());

    assert!(intruded.is_err(), "{intruded:?}");
    assert!(
        matches!(
            after,
            Err(Error::Connection { .. } | Error::Dispatch { .. })
        ),
        "{after:?}"
    );
}
