use egui::{Context, Pos2, Rect, vec2};
use glam::{DVec3, Mat3, Vec3};
use laurus_render::{Exposure, Standing as InTheWorld, View};
use laurus_runtime::Stage;
use laurus_scene::{Place, Standing, View as Seen};

use crate::{face::stands_in_the_world, views::stood_back};

const NEAREST: f32 = 0.02;
const PAST_THE_NEAREST: f64 = 1.001;
const ROOM_AROUND_WHAT_IS_FRAMED: f32 = 1.25;
const THOUSANDTHS: f32 = 1000.0;
const LEAST_METRES_HIGH: f32 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: DVec3,
    pub toward: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub at: DVec3,
    pub right: Vec3,
    pub up: Vec3,
    pub toward: Vec3,
    half_height: f32,
    shown_in: Rect,
    drawn: View,
    about: DVec3,
    is_flat: bool,
    is_an_onlooker: bool,
}

pub fn stood_and_seen(view: &View) -> (Standing, Seen) {
    let right = view.toward.cross(view.up).normalize_or(Vec3::X);
    let stands = Standing {
        at: view.position,
        turned: Mat3::from_cols(right, right.cross(view.toward), -view.toward),
    };
    let seen = Seen {
        field: (view.vertical_field.to_degrees() * 100.0).round() / 100.0,
        high: view
            .flat
            .map(|flat| ((flat.high * 100.0).round() / 100.0).max(LEAST_METRES_HIGH)),
        stops: match view.exposure {
            Exposure::Held { stops } => Some(stops),
            Exposure::Metered { .. } => None,
        },
        brighter: match view.exposure {
            Exposure::Metered { brighter } => brighter,
            Exposure::Held { .. } => 0.0,
        },
        white: view.white,
        lift: view.grade.grade.lift,
        gamma: view.grade.grade.gamma,
        gain: view.grade.grade.gain,
        contrast: view.grade.grade.contrast,
        saturation: view.grade.grade.saturation,
        warmth: view.grade.grade.warmth,
        tint: view.grade.grade.tint,
        table: String::new(),
        table_shows: 1.0,
        vignette: view.grade.vignette.strength,
        vignette_reaches: view.grade.vignette.reach,
        ..Seen::default()
    };

    (stands, seen)
}

pub fn as_a_view_of(stage: &Stage, view: &View) -> View {
    if stage.flat().is_some() {
        *view
    } else {
        stood_back(view, view.toward)
    }
}

pub fn rounded(place: &Place) -> Place {
    let turned = |degrees: f32| (degrees * THOUSANDTHS).round() / THOUSANDTHS;
    let metres = |metres: f64| (metres * f64::from(THOUSANDTHS)).round() / f64::from(THOUSANDTHS);

    Place {
        at: place.at.map(metres),
        bearing: turned(place.bearing),
        pitch: turned(place.pitch),
        roll: turned(place.roll),
        scale: place.scale,
    }
}

impl Ray {
    pub fn point(&self, metres: f32) -> DVec3 {
        self.from + (self.toward * metres).as_dvec3()
    }

    pub fn meets_plane(&self, through: DVec3, facing: Vec3) -> Option<DVec3> {
        let toward = self.toward.dot(facing);

        if toward.abs() < 1e-4 {
            return None;
        }

        let metres = (through - self.from).dot(facing.as_dvec3()) / f64::from(toward);

        (metres > 0.0).then(|| self.from + self.toward.as_dvec3() * metres)
    }

    pub fn nearest_along(&self, through: DVec3, axis: Vec3) -> Option<f64> {
        let between = (through - self.from).as_vec3();
        let alike = self.toward.dot(axis);
        let apart = 1.0 - alike * alike;

        (apart > 1e-4)
            .then(|| f64::from((alike * between.dot(self.toward) - between.dot(axis)) / apart))
    }
}

impl Camera {
    pub fn of(looked: &View, shown_in: Rect) -> Self {
        let view = looked.drawn();
        let toward = view.toward.normalize_or(Vec3::NEG_Z);

        let right = toward.cross(view.up).normalize_or(Vec3::X);

        Self {
            at: view.position,
            right,
            up: right.cross(toward),
            toward,
            half_height: (view.vertical_field * 0.5).tan(),
            shown_in,
            drawn: view,
            about: looked.position,
            is_flat: looked.flat.is_some(),
            is_an_onlooker: false,
        }
    }

    pub fn of_an_onlooker(view: &View, shown_in: Rect) -> Self {
        Self {
            is_an_onlooker: true,
            ..Self::of(view, shown_in)
        }
    }

    pub const fn shown_in(&self) -> Rect {
        self.shown_in
    }

    pub const fn about(&self) -> DVec3 {
        self.about
    }

    pub const fn is_flat(&self) -> bool {
        self.is_flat
    }

    pub fn amid_the_world(&self, context: &Context, within: Rect, standing: InTheWorld) -> Rect {
        if self.is_an_onlooker {
            within
        } else {
            stands_in_the_world(context, within, standing)
        }
    }

    fn pixels_a_slope(&self) -> f32 {
        self.shown_in.height() * 0.5 / self.half_height
    }

    fn seen_from_here(&self, point: DVec3) -> Vec3 {
        let away = (point - self.at).as_vec3();

        Vec3::new(
            away.dot(self.right),
            away.dot(self.up),
            away.dot(self.toward),
        )
    }

    fn on_the_screen(&self, seen: Vec3) -> Pos2 {
        let slope = self.pixels_a_slope() / seen.z;

        self.shown_in.center() + vec2(seen.x * slope, -seen.y * slope)
    }

    pub fn shows(&self, point: DVec3) -> Option<Pos2> {
        let seen = self.seen_from_here(point);

        (seen.z > NEAREST).then(|| self.on_the_screen(seen))
    }

    pub fn shows_line(&self, from: DVec3, to: DVec3) -> Option<[Pos2; 2]> {
        let [mut from, mut to] = [from, to].map(|point| self.seen_from_here(point));

        if from.z <= NEAREST && to.z <= NEAREST {
            return None;
        }

        let cut = |behind: Vec3, before: Vec3| {
            before.lerp(behind, (before.z - NEAREST) / (before.z - behind.z))
        };

        if from.z < NEAREST {
            from = cut(from, to);
        } else if to.z < NEAREST {
            to = cut(to, from);
        }

        Some([from, to].map(|seen| self.on_the_screen(seen)))
    }

    pub fn ahead(&self, point: DVec3) -> f64 {
        (point - self.at).dot(self.toward.as_dvec3())
    }

    pub fn before_the_eye(&self, from: DVec3, to: DVec3) -> Option<[DVec3; 2]> {
        let least = f64::from(NEAREST) * PAST_THE_NEAREST;
        let [one, other] = [from, to].map(|point| self.ahead(point));

        if one < least && other < least {
            return None;
        }

        let cut = || from.lerp(to, (least - one) / (other - one));

        Some([
            if one < least { cut() } else { from },
            if other < least { cut() } else { to },
        ])
    }

    pub fn ray(&self, through: Pos2) -> Ray {
        let in_it = through - self.shown_in.min;
        let size = self.shown_in.size();

        let sightline = self.drawn.sightline([in_it.x, in_it.y], [size.x, size.y]);

        Ray {
            from: sightline.from,
            toward: sightline.toward,
        }
    }

    pub fn point_shown_at(&self, through: Pos2, metres_ahead: f32) -> DVec3 {
        let ray = self.ray(through);

        ray.point(metres_ahead / ray.toward.dot(self.toward).max(1e-3))
    }

    pub fn metres_a_point_at(&self, point: DVec3) -> f32 {
        self.seen_from_here(point).z.max(NEAREST) / self.pixels_a_slope()
    }

    pub fn high_to_see(&self, radius: f32) -> f32 {
        let narrower = (self.shown_in.width() / self.shown_in.height().max(1.0)).min(1.0);

        2.0 * radius * ROOM_AROUND_WHAT_IS_FRAMED / narrower.max(1e-3)
    }

    pub fn stands_back_to_see(&self, centre: DVec3, radius: f32) -> DVec3 {
        let narrower = (self.shown_in.width() / self.shown_in.height().max(1.0)).min(1.0);
        let slope = self.half_height * narrower;
        let sine = slope / (1.0 + slope * slope).sqrt();
        let back = radius * ROOM_AROUND_WHAT_IS_FRAMED / sine.max(1e-3);

        centre - (self.toward * back).as_dvec3()
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};
    use glam::{DVec3, Vec3};
    use laurus_render::{Exposure, Grading, Lens, Shutter, View};

    use super::Camera;

    fn camera() -> Camera {
        Camera::of(
            &View {
                position: DVec3::new(1.0, 2.0, 3.0),
                toward: Vec3::new(0.3, -0.2, -1.0).normalize(),
                up: Vec3::Y,
                vertical_field: 1.0,
                exposure: Exposure::Metered { brighter: 0.0 },
                white: None,
                flat: None,
                grade: Grading::NONE,
                lens: Lens::NONE,
                shutter: Shutter::NONE,
            },
            Rect::from_min_max(pos2(100.0, 50.0), pos2(900.0, 650.0)),
        )
    }

    #[test]
    fn a_ray_through_where_a_point_is_shown_passes_through_the_point() {
        let camera = camera();
        let point = DVec3::new(2.0, 1.0, -4.0);

        let shown = camera.shows(point).expect("a point ahead");
        let ray = camera.ray(shown);
        let away = (point - ray.from).length() as f32;

        assert!((ray.point(away) - point).length() < 1e-4);
        assert_eq!(camera.shows(DVec3::new(1.0, 2.0, 30.0)), None);

        let ahead = (point - camera.at).as_vec3().dot(camera.toward);

        assert!((camera.point_shown_at(shown, ahead) - point).length() < 1e-4);
    }

    #[test]
    fn a_line_past_the_eye_is_cut_where_it_goes_behind() {
        let camera = camera();
        let ahead = DVec3::new(1.0, 1.0, -4.0);
        let behind = DVec3::new(1.0, 1.0, 40.0);

        let there = camera.shows_line(ahead, behind).expect("a line");
        let back = camera.shows_line(behind, ahead).expect("a line");

        assert_eq!(there[0], camera.shows(ahead).expect("a point"));
        assert_eq!([back[1], back[0]], there);
        assert!(there[1].x.is_finite() && there[1].y.is_finite());
        assert_eq!(camera.shows_line(behind, behind), None);
    }

    #[test]
    fn a_ray_meets_a_plane_and_comes_nearest_an_axis_where_they_cross() {
        let camera = camera();
        let on_the_axis = DVec3::new(2.5, 0.0, -2.0);

        let ray = camera.ray(camera.shows(on_the_axis).expect("a point"));
        let along = ray
            .nearest_along(DVec3::new(0.0, 0.0, -2.0), Vec3::X)
            .expect("not alongside");
        let met = ray.meets_plane(DVec3::ZERO, Vec3::Y).expect("the ground");

        assert!((along - 2.5).abs() < 1e-3, "{along}");
        assert!((met - on_the_axis).length() < 1e-3, "{met}");
    }

    #[test]
    fn what_is_framed_fits_whole() {
        let mut camera = camera();
        let centre = DVec3::new(10.0, 0.0, 5.0);

        camera.at = camera.stands_back_to_see(centre, 2.0);

        for side in [camera.right, camera.up, -camera.right, -camera.up] {
            let shown = camera
                .shows(centre + (side * 2.0).as_dvec3())
                .expect("a point ahead");

            assert!(camera.shown_in.contains(shown), "{shown}");
        }
    }
}
