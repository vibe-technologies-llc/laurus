use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filled {
    Box([DVec3; 2]),
    Wedge([DVec3; 6]),
}
