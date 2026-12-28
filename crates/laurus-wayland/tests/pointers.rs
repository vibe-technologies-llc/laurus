use std::sync::Arc;

use laurus_platform::{Cursor, Event, PointerPicture, Request, Size, Wait, Window as _};
use laurus_wayland::Window;
use wayland_protocols::wp::{
    cursor_shape::v1::server::wp_cursor_shape_device_v1::Shape,
    tablet::zv2::server::zwp_tablet_tool_v2::{Type, ZwpTabletToolV2},
};

use crate::{
    hosted::Compositor,
    seats::{is_listened_to, once},
    standin::{Drawn, Offers, OnTheTablet, PointedWith, StandIn},
    window::{EACH_WAIT, request, seen_within},
    witness::Hand,
};

const PIXELS: [i32; 2] = [48, 30];
const POINTS: [i32; 2] = [32, 20];
const HOT: [i32; 2] = [3, 5];

fn picture() -> Arc<PointerPicture> {
    let [width, height] = PIXELS.map(i32::cast_unsigned);

    PointerPicture::of(
        Size { width, height },
        vec![[200, 100, 0, 255]; (width * height) as usize],
        POINTS.map(i32::cast_unsigned),
        HOT.map(i32::cast_unsigned),
    )
    .map(Arc::new)
    .expect("a picture")
}

fn pointed_at_over(offers: Offers) -> (StandIn, Window) {
    let (stands_in, client) = StandIn::that_offers(offers, 1);
    let mut window = Window::open_over(client, &request(640, 480)).expect("a window");

    is_listened_to(&stands_in, &mut window, 1);

    stands_in.does(|desk| {
        desk.points_at(1, 5.0, 7.0);
    });
    once(
        &stands_in,
        &mut window,
        |desk, number| !desk.seated(number).pointed_with.is_empty(),
        1,
    );

    (stands_in, window)
}

fn settles(window: &mut Window) {
    for _ in 0..5 {
        window
            .pump(Wait::UpTo(EACH_WAIT), &mut Vec::new())
            .expect("a living connection");
    }
}

fn pen_comes_near(stands_in: &StandIn, is: Type) -> ZwpTabletToolV2 {
    stands_in.does(move |desk| {
        let surface = desk.surface();
        let OnTheTablet { tablet, tool } = desk.lays_a_pen_down(1, is);

        tool.proximity_in(desk.next(), &tablet, &surface);
        tool.motion(10.0, 12.0);
        tool.frame(1);

        tool
    })
}

#[test]
fn a_pointer_is_drawn_by_a_picture_as_large_as_it_is_in_points_and_is_the_persons_own_again_after()
{
    let (stands_in, mut window) = pointed_at_over(Offers::PicturesToo);
    let picture = picture();

    window.draw_the_pointer(Some(Arc::clone(&picture)));
    window.draw_the_pointer(Some(picture));
    window.point_with(Cursor::Text);
    window.draw_the_pointer(None);
    settles(&mut window);

    let (pointed_with, drawn) =
        stands_in.does(|desk| (desk.seated(1).pointed_with.clone(), desk.drawn.clone()));

    assert_eq!(
        pointed_with,
        [
            PointedWith::Shape(Shape::Default),
            PointedWith::Picture { hot: HOT },
            PointedWith::Picture { hot: HOT },
            PointedWith::Shape(Shape::Text),
        ]
    );
    assert_eq!(
        drawn,
        [Drawn {
            pixels: PIXELS,
            points: POINTS
        }; 2]
    );
}

#[test]
fn a_pointer_that_comes_back_is_drawn_by_its_picture_again() {
    let (stands_in, mut window) = pointed_at_over(Offers::PicturesToo);

    window.draw_the_pointer(Some(picture()));
    settles(&mut window);

    stands_in.does(|desk| {
        let surface = desk.surface();
        let serial = desk.next();
        let pointer = desk.seated(1).pointers[0].clone();

        pointer.leave(serial, &surface);
        pointer.frame();
        desk.points_at(1, 9.0, 9.0);
    });
    settles(&mut window);

    let pointed_with = stands_in.does(|desk| desk.seated(1).pointed_with.clone());

    assert_eq!(
        pointed_with,
        [
            PointedWith::Shape(Shape::Default),
            PointedWith::Picture { hot: HOT },
            PointedWith::Picture { hot: HOT },
        ]
    );
}

#[test]
fn where_no_picture_can_be_shown_the_pointer_is_a_shape_as_ever() {
    let (stands_in, mut window) = pointed_at_over(Offers::WhatEverySeatNeeds);

    window.draw_the_pointer(Some(picture()));
    window.point_with(Cursor::Hand);
    settles(&mut window);

    let pointed_with = stands_in.does(|desk| desk.seated(1).pointed_with.clone());

    assert!(
        pointed_with
            .iter()
            .all(|with| matches!(with, PointedWith::Shape(_))),
        "{pointed_with:?}"
    );
    assert_eq!(
        pointed_with.last(),
        Some(&PointedWith::Shape(Shape::Pointer))
    );
}

#[test]
fn a_compositor_takes_a_picture_for_the_pointer_at_a_scale_between_whole_ones() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };
    let filled = Request {
        fills_the_screen: true,
        screen: None,
        ..request(640, 480)
    };

    let mut window = Window::open_over(compositor.connection(), &filled).expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    let mut hand = Hand::of(compositor.connection());
    let is_there = |event: &Event| matches!(event, Event::PointerEntered { .. });

    window.draw_the_pointer(Some(picture()));
    hand.points_at([200.0, 150.0]);
    seen_within(&mut window, is_there);
    settles(&mut window);

    window.draw_the_pointer(Some(picture()));
    settles(&mut window);
    window.draw_the_pointer(None);
    settles(&mut window);
}

#[test]
fn a_pen_that_comes_near_shows_the_picture_with_its_hot_spot() {
    let (stands_in, client) = StandIn::that_offers(Offers::PicturesToo, 1);
    let mut window = Window::open_over(client, &request(640, 480)).expect("a window");

    is_listened_to(&stands_in, &mut window, 1);
    window.draw_the_pointer(Some(picture()));
    pen_comes_near(&stands_in, Type::Pen);
    once(
        &stands_in,
        &mut window,
        |desk, number| !desk.seated(number).pen_pointed_with.is_empty(),
        1,
    );
    settles(&mut window);

    let (pointed_with, surfaces, drawn) = stands_in.does(|desk| {
        let seated = desk.seated(1);

        (
            seated.pen_pointed_with.clone(),
            seated.pen_surfaces.clone(),
            desk.drawn.clone(),
        )
    });

    assert_eq!(pointed_with, [PointedWith::Picture { hot: HOT }]);
    assert_eq!(surfaces.len(), 1);
    assert_eq!(
        drawn,
        [Drawn {
            pixels: PIXELS,
            points: POINTS,
        }]
    );
}

#[test]
fn taking_the_picture_away_gives_a_pen_its_shape_back() {
    let (stands_in, client) = StandIn::that_offers(Offers::PicturesToo, 1);
    let mut window = Window::open_over(client, &request(640, 480)).expect("a window");

    is_listened_to(&stands_in, &mut window, 1);
    pen_comes_near(&stands_in, Type::Pen);
    once(
        &stands_in,
        &mut window,
        |desk, number| !desk.seated(number).pen_pointed_with.is_empty(),
        1,
    );

    window.draw_the_pointer(Some(picture()));
    window.point_with(Cursor::Text);
    window.draw_the_pointer(None);
    settles(&mut window);

    let pointed_with = stands_in.does(|desk| desk.seated(1).pen_pointed_with.clone());

    assert_eq!(
        pointed_with,
        [
            PointedWith::Shape(Shape::Default),
            PointedWith::Picture { hot: HOT },
            PointedWith::Picture { hot: HOT },
            PointedWith::Shape(Shape::Text),
        ]
    );
}

#[test]
fn a_pens_picture_is_hidden_while_the_pointer_is_held() {
    let (stands_in, client) = StandIn::that_offers(Offers::PicturesToo, 1);
    let mut window = Window::open_over(client, &request(640, 480)).expect("a window");

    is_listened_to(&stands_in, &mut window, 1);
    window.draw_the_pointer(Some(picture()));
    pen_comes_near(&stands_in, Type::Pen);
    once(
        &stands_in,
        &mut window,
        |desk, number| !desk.seated(number).pen_pointed_with.is_empty(),
        1,
    );

    window.hold_the_pointer(true);
    seen_within(&mut window, |event| *event == Event::PointerHeld(true));
    settles(&mut window);

    window.hold_the_pointer(false);
    seen_within(&mut window, |event| *event == Event::PointerHeld(false));
    settles(&mut window);

    let pointed_with = stands_in.does(|desk| desk.seated(1).pen_pointed_with.clone());

    assert_eq!(
        pointed_with,
        [
            PointedWith::Picture { hot: HOT },
            PointedWith::Nothing,
            PointedWith::Picture { hot: HOT },
        ]
    );
}

#[test]
fn the_mouses_surface_and_the_pens_are_not_the_same() {
    let (stands_in, mut window) = pointed_at_over(Offers::PicturesToo);
    let first = pen_comes_near(&stands_in, Type::Pen);

    once(
        &stands_in,
        &mut window,
        |desk, number| !desk.seated(number).pen_pointed_with.is_empty(),
        1,
    );
    window.draw_the_pointer(Some(picture()));
    settles(&mut window);

    stands_in.does(move |_| {
        first.proximity_out();
        first.frame(2);
    });
    seen_within(&mut window, |event| *event == Event::PenLeft);

    pen_comes_near(&stands_in, Type::Eraser);
    once(
        &stands_in,
        &mut window,
        |desk, number| desk.seated(number).pen_surfaces.len() >= 2,
        1,
    );
    settles(&mut window);

    let (mouse_surfaces, pen_surfaces) = stands_in.does(|desk| {
        let seated = desk.seated(1);

        (seated.pointer_surfaces.clone(), seated.pen_surfaces.clone())
    });

    assert!(!mouse_surfaces.is_empty());
    assert!(pen_surfaces.len() >= 2);
    assert_ne!(mouse_surfaces[0], pen_surfaces[0]);
    assert_ne!(pen_surfaces[0], pen_surfaces[1]);
}
