use glam::{DVec3, Vec2, Vec3, Vec3Swizzles};
use laurus_scene::{
    FlatShape, Id, LINE, MOST_CORNERS, POLYGON, Part, Standing, corners_of, corners_written,
};

use crate::{
    bench::Bench,
    camera::Ray,
    document::{Document, Hand},
    handles::Steps,
    shaping::Cannot,
};

const POINTS: &str = "points";
const FEWEST_OF_A_LINE: usize = 2;
const FEWEST_OF_A_POLYGON: usize = 3;
const STEPS_A_METRE: f32 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Corners {
    all: Vec<Vec2>,
    goes_round: bool,
    ends_where_it_begins: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Moves(usize),
    Adds(usize),
    TakesOut(usize),
}

#[derive(Clone, Debug)]
pub struct Cornered {
    pub id: Id,
    pub standing: Standing,
    pub corners: Corners,
}

pub struct Pulling {
    id: Id,
    hand: Hand,
    deed: &'static str,
    standing: Standing,
    before: Corners,
    corners: Corners,
    written: Corners,
    pulls: Option<usize>,
    pressed: Vec2,
    away: Vec2,
    has_moved: bool,
}

fn nearest_on([from, to]: [Vec2; 2], point: Vec2) -> (Vec2, f32) {
    let along = to - from;
    let share = if along.length_squared() > 0.0 {
        ((point - from).dot(along) / along.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (from + along * share, share)
}

impl Corners {
    pub fn of(shape: &FlatShape) -> laurus_scene::Result<Self> {
        let mut all = corners_of(&shape.points)?;
        let goes_round = shape.form == POLYGON;

        let ends_where_it_begins =
            !goes_round && all.len() > FEWEST_OF_A_POLYGON && all.first() == all.last();

        if ends_where_it_begins {
            all.pop();
        }

        Ok(Self {
            all,
            goes_round,
            ends_where_it_begins,
        })
    }

    pub fn all(&self) -> &[Vec2] {
        &self.all
    }

    const fn closes(&self) -> bool {
        self.goes_round || self.ends_where_it_begins
    }

    const fn fewest(&self) -> usize {
        if self.closes() {
            FEWEST_OF_A_POLYGON
        } else {
            FEWEST_OF_A_LINE
        }
    }

    pub const fn are_too_few(&self) -> bool {
        self.all.len() < self.fewest()
    }

    pub fn sides(&self) -> impl Iterator<Item = [Vec2; 2]> {
        let count = self.all.len();
        let sides = match count {
            0 | 1 => 0,
            _ if self.closes() => count,
            _ => count - 1,
        };

        (0..sides).map(move |side| [self.all[side], self.all[(side + 1) % count]])
    }

    pub fn nearest_side(&self, point: Vec2) -> Option<(usize, Vec2)> {
        self.sides()
            .enumerate()
            .map(|(side, ends)| (side, nearest_on(ends, point).0))
            .min_by(|(_, one), (_, other)| {
                one.distance_squared(point)
                    .total_cmp(&other.distance_squared(point))
            })
    }

    pub fn would_go(&self, point: Vec2) -> usize {
        let count = self.all.len();
        let Some((side, _)) = self.nearest_side(point) else {
            return count;
        };

        if self.closes() {
            return side + 1;
        }

        let (_, share) = nearest_on([self.all[side], self.all[side + 1]], point);

        match (side, share) {
            (0, 0.0) => 0,
            (side, 1.0) if side + 2 == count => count,
            _ => side + 1,
        }
    }

    pub fn may(&self, does: Does) -> bool {
        match does {
            Does::Moves(at) => at < self.all.len(),
            Does::Adds(at) => at <= self.all.len() && self.all.len() < MOST_CORNERS - 1,
            Does::TakesOut(at) => at < self.all.len() && self.all.len() > self.fewest(),
        }
    }

    pub fn written(&self) -> String {
        let begins_again = self.all.first().filter(|_| self.ends_where_it_begins);
        let all: Vec<Vec2> = self.all.iter().chain(begins_again).copied().collect();

        corners_written(&all)
    }
}

impl Does {
    pub const fn deed(self) -> &'static str {
        match self {
            Self::Moves(_) => "move a corner",
            Self::Adds(_) => "add a corner",
            Self::TakesOut(_) => "take out a corner",
        }
    }
}

fn shape_chosen(bench: &Bench) -> Option<(&Id, FlatShape)> {
    let (document, id) = (bench.document.as_ref()?, bench.foremost.as_ref()?);

    let written = document.scene().entities.get(id)?;

    if !written.parts.contains_key(FlatShape::NAME) {
        return None;
    }

    written
        .part::<FlatShape>()
        .filter(|shape| [POLYGON, LINE].contains(&shape.form.as_str()))
        .map(|shape| (id, shape))
}

pub fn corners_are_chosen(bench: &Bench) -> bool {
    shape_chosen(bench).is_some()
}

pub fn chosen(bench: &Bench, standing: Option<Standing>) -> Result<Cornered, Cannot> {
    let (id, shape) = shape_chosen(bench).ok_or(Cannot::NothingIsChosen)?;

    Ok(Cornered {
        id: id.clone(),
        standing: standing.ok_or(Cannot::IsNotHereYet)?,
        corners: Corners::of(&shape).map_err(|_| Cannot::HoldsNoCorners)?,
    })
}

pub fn met(standing: &Standing, ray: Ray) -> Option<Vec2> {
    let within = ray.meets_plane(standing.at, standing.toward(Vec3::Z))?;
    let local = standing.turned.inverse() * (within - standing.at).as_vec3();

    local.is_finite().then(|| local.xy())
}

pub fn stands(standing: &Standing, corner: Vec2) -> DVec3 {
    standing.point(corner.extend(0.0))
}

fn tidied(corner: Vec2, (snaps, steps): (bool, Steps)) -> Vec2 {
    corner
        .to_array()
        .map(|side| {
            let side = steps.snapped(f64::from(side), snaps) as f32;

            (side * STEPS_A_METRE).round() / STEPS_A_METRE + 0.0
        })
        .into()
}

impl Pulling {
    pub fn begun(cornered: &Cornered, hand: Hand, does: Does, at: Vec2) -> Option<Self> {
        if !cornered.corners.may(does) {
            return None;
        }

        let before = cornered.corners.clone();
        let mut corners = before.clone();
        let mut away = Vec2::ZERO;

        let pulls = match does {
            Does::Moves(corner) => {
                away = corners.all[corner] - at;

                Some(corner)
            }

            Does::Adds(corner) => {
                corners
                    .all
                    .insert(corner, tidied(at, (false, Steps::default())));

                Some(corner)
            }

            Does::TakesOut(corner) => {
                corners.all.remove(corner);

                None
            }
        };

        Some(Self {
            id: cornered.id.clone(),
            hand,
            deed: does.deed(),
            standing: cornered.standing,
            written: before.clone(),
            before,
            corners,
            pulls,
            pressed: at,
            away,
            has_moved: false,
        })
    }

    pub const fn standing(&self) -> &Standing {
        &self.standing
    }

    pub const fn corners(&self) -> &Corners {
        &self.corners
    }

    pub const fn pulls(&self) -> Option<usize> {
        self.pulls
    }

    pub fn goes(&mut self, document: &mut Document, to: Option<(Vec2, bool)>, steps: Steps) {
        if let (Some(pulled), Some((to, snaps))) = (self.pulls, to) {
            self.has_moved |= to != self.pressed;

            if self.has_moved {
                self.corners.all[pulled] = tidied(to + self.away, (snaps, steps));
            }
        }

        self.writes(document);
    }

    fn writes(&mut self, document: &mut Document) {
        if self.corners == self.written {
            return;
        }

        let text = self.corners.written();

        document.edit(self.deed, Some(self.hand), |editing| {
            if let Some(table) = editing
                .entity(&self.id)
                .and_then(|written| written.parts.get_mut(FlatShape::NAME))
            {
                table.insert(POINTS.to_owned(), text.into());
            }
        });

        self.written = self.corners.clone();
    }

    pub fn gives_up(self, document: &mut Document) {
        if self.written != self.before {
            document.takes_back(self.hand);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use laurus_scene::{FlatShape, LINE, POLYGON};

    use super::{Corners, Does};

    fn corners(form: &str, points: &str) -> Corners {
        Corners::of(&FlatShape {
            form: form.to_owned(),
            points: points.to_owned(),
            ..FlatShape::default()
        })
        .expect("corners")
    }

    #[test]
    fn a_corner_added_goes_between_those_it_is_nearest_or_past_the_end_of_a_line() {
        let square = corners(POLYGON, "0 0, 2 0, 2 2, 0 2");
        let line = corners(LINE, "0 0, 2 0, 2 2");
        let ring = corners(LINE, "0 0, 2 0, 2 2, 0 0");
        let nothing = corners(POLYGON, "");

        assert_eq!(square.would_go(Vec2::new(1.0, -0.5)), 1);
        assert_eq!(square.would_go(Vec2::new(-0.5, 1.0)), 4);

        assert_eq!(line.would_go(Vec2::new(-1.0, 0.0)), 0);
        assert_eq!(line.would_go(Vec2::new(1.0, 0.2)), 1);
        assert_eq!(line.would_go(Vec2::new(2.0, 3.0)), 3);

        assert_eq!(ring.would_go(Vec2::new(0.9, 1.1)), 3);
        assert_eq!(ring.written(), "0 0, 2 0, 2 2, 0 0");

        assert_eq!(nothing.would_go(Vec2::ONE), 0);
        assert!(nothing.are_too_few());
    }

    #[test]
    fn a_shape_never_loses_the_corners_it_cannot_do_without() {
        let triangle = corners(POLYGON, "0 0, 2 0, 2 2");
        let square = corners(POLYGON, "0 0, 2 0, 2 2, 0 2");
        let line = corners(LINE, "0 0, 2 0");

        assert!(!triangle.may(Does::TakesOut(0)));
        assert!(square.may(Does::TakesOut(3)));
        assert!(!square.may(Does::TakesOut(4)));
        assert!(!line.may(Does::TakesOut(1)));
    }
}
