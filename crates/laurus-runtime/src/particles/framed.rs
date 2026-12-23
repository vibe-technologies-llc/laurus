use glam::{DVec3, Vec3};
use laurus_scene::effect::{Begins, Flow, Gives};

const FALLS_A_SECOND_SQUARED: f32 = 9.81;
const MOMENTS_OF_A_WAY: u8 = 8;
const LEAST_DRAG_OF_AN_AGE: f32 = 1e-2;
const A_SWIRL_CARRIES: f32 = 0.6;
const ACROSS: f32 = 90.0;

type Room = [Vec3; 2];

fn middle(flow: &Flow, gives: Gives) -> Vec3 {
    let reach = flow.reaches[gives as usize];

    (reach.least + reach.most) * 0.5
}

fn gone_by(drag: f32, age: f32) -> [f32; 2] {
    if drag * age < LEAST_DRAG_OF_AN_AGE {
        return [age, age * age * 0.5];
    }

    let gone = (1.0 - (-drag * age).exp()) / drag;

    [gone, (age - gone) / drag]
}

fn with_both([least, most]: Room, [other_least, other_most]: Room) -> Room {
    [least.min(other_least), most.max(other_most)]
}

fn ends_in(flow: &Flow, begun_in: Room) -> Room {
    let life = middle(flow, Gives::Life).x;
    let speed = middle(flow, Gives::Speed).x;
    let spread = middle(flow, Gives::Spread).x;
    let toward = middle(flow, Gives::Toward).normalize_or(Vec3::Y);
    let falls = Vec3::NEG_Y * FALLS_A_SECOND_SQUARED * middle(flow, Gives::Weight).x;

    let (ahead, aside) = if spread < ACROSS {
        let (aside, ahead) = spread.to_radians().sin_cos();

        (ahead, aside)
    } else {
        (0.0, 1.0)
    };
    let swirled = middle(flow, Gives::Swirls).x * A_SWIRL_CARRIES;
    let as_large_as = flow.reaches[Gives::Size as usize].most.x.max(0.0) * 0.5;

    (0..=MOMENTS_OF_A_WAY)
        .map(|moment| f32::from(moment) / f32::from(MOMENTS_OF_A_WAY))
        .map(|share| {
            let [gone, fallen] = gone_by(flow.drag, life * share);

            let went = toward * speed * ahead * gone + falls * fallen;
            let around = Vec3::splat(speed.abs() * aside * gone + swirled * share + as_large_as);

            [begun_in[0] + went - around, begun_in[1] + went + around]
        })
        .reduce(with_both)
        .unwrap_or(begun_in)
}

pub fn where_it_is_mostly_seen(flows: &[Flow]) -> Option<[DVec3; 2]> {
    let mut rooms: Vec<Room> = Vec::with_capacity(flows.len());

    for flow in flows {
        let half = flow.size * 0.5;
        let begun_by = match flow.begins {
            Begins::ByItself { .. } => None,
            Begins::LetGo { of, .. } => rooms.get(of).copied(),
        };
        let [least, most] = begun_by.unwrap_or_default();

        rooms.push(ends_in(
            flow,
            [least + flow.at - half, most + flow.at + half],
        ));
    }

    rooms
        .into_iter()
        .reduce(with_both)
        .map(|room| room.map(Vec3::as_dvec3))
}

#[cfg(test)]
mod tests {
    use laurus_scene::effect::{EffectFile, Given, Others};

    use super::*;

    fn room_of(moves: &str) -> [DVec3; 2] {
        let text = format!(
            "laurus = \"effect\"\nversion = 1\n\n\
             [nodes.sparks]\nis = \"emitter\"\nbirths = \"goes\"\nmotion = \"moves\"\nlife = 2\n\n\
             [nodes.goes]\nis = \"births\"\n\n\
             [nodes.moves]\nis = \"moves\"\n{moves}\n"
        );
        let flows = EffectFile::read(&text)
            .expect("an effect")
            .nodes()
            .flows("sparks.toml", &Given::new(), &Others::new())
            .expect("flows");

        where_it_is_mostly_seen(&flows).expect("a room")
    }

    #[test]
    fn what_rises_is_seen_above_where_it_begins_and_what_falls_below_it() {
        let [least, most] = room_of("speed = 3\nspread = 5\nweight = 0\ndrag = 0");

        assert!(most.y > 5.0 && most.y < 8.0, "{most}");
        assert!(least.y > -1.0, "{least}");
        assert!(most.x < 1.5, "{most}");

        let [least, most] = room_of("speed = 0\nspread = 0\nweight = 1\ndrag = 0");

        assert!(least.y < -15.0, "{least}");
        assert!(most.y < 1.0, "{most}");
    }

    #[test]
    fn what_flies_every_way_is_seen_all_around() {
        let [least, most] = room_of("speed = 3\nspread = 180\nweight = 0\ndrag = 0");

        assert!((least + most).length() < 1e-3);
        assert!(most.min_element() > 5.0);
    }
}
