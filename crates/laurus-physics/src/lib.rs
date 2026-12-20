mod around;
mod closers;
mod fluids;
mod form;
mod joints;
mod layers;
mod motors;
mod parts;
mod physics;
mod resting;
mod sorting;
mod steps;
mod thickets;
mod underfoot;
mod walking;

pub use crate::{
    fluids::{Fluid, fluids_push},
    form::{Cast, Form, Forms, Piece},
    joints::{Hinge, Rail, Rope, Socket, Spring, Weld, joints_break, joints_hold},
    parts::{Body, Solid, Walker},
    physics::{Met, Moving, Past, Physics, Touches, would_meet},
    steps::{bodies_move, bodies_take_their_places},
    thickets::{Grows, Stem, Thicket, thickets_stand},
    underfoot::{ground_under, who_walks},
    walking::{Doing, KEPT_FROM_WHAT_IS_MET, Walking, walkers_walk},
};
