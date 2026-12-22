use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::Physics;

const KEPT_FROM_WHAT_STOPS_IT: f64 = 0.05;

pub struct Room<'a> {
    pub physics: &'a Physics,
    pub is_past: &'a dyn Fn(Entity) -> bool,
    pub across: f64,
}

impl Room<'_> {
    pub fn toward(&self, from: DVec3, way: Vec3, farthest: f64) -> f64 {
        self.physics
            .room_past(from, way, [farthest, self.across], self.is_past)
            .clamp(0.0, farthest)
    }

    pub fn gone(&self, from: DVec3, by: DVec3) -> DVec3 {
        let (way, far) = (by.normalize_or_zero(), by.length());

        let room = self.toward(from, way.as_vec3(), far + KEPT_FROM_WHAT_STOPS_IT);

        from + way * (room - KEPT_FROM_WHAT_STOPS_IT).clamp(0.0, far)
    }
}
