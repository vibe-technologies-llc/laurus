use glam::{Vec2, Vec3};

use super::{Evaluated, Held, each, float, lane_of, one, record, three, two, whole};
use crate::nodes::{
    Met,
    by_hand::{celled, grained, noise, scattered, smoothstep},
};

fn spot(at: Vec2, over: Vec2, under: Vec2, level: f32) -> Held {
    record([
        ("at", two(at)),
        ("over", two(over)),
        ("under", two(under)),
        ("level", one(level)),
    ])
}

fn spot_of(met: &Met, at: Vec2) -> Held {
    spot(at, met.steps[0].1, met.steps[1].1, -1.0)
}

pub fn part(base: &Held, part: &str) -> Evaluated<Held> {
    match base {
        Held::Record(_) => base.field(part).cloned(),

        Held::Place(met) => Ok(match part {
            "spot" => spot_of(met, met.spot),
            "world" => three(met.world),
            "normal" => three(met.normal),
            "tangent" => three(met.tangent),
            "bitangent" => three(met.bitangent),
            "fromTheEye" => three(met.from_the_eye),
            "seconds" => one(met.seconds),
            "thing" => whole(met.thing as f32),
            other => return Err(format!("place.{other} is not run here")),
        }),

        Held::Numbers { of, is_whole } => {
            let mut found = Vec::new();

            for letter in part.chars() {
                let lane = lane_of(letter)?;

                found.push(of.get(lane).copied().unwrap_or(of[0]));
            }

            Ok(Held::Numbers {
                of: found,
                is_whole: *is_whole,
            })
        }

        held => Err(format!("{held:?} has no {part}")),
    }
}

fn read(picture: &str, at: Vec2) -> Held {
    let kind = picture
        .bytes()
        .fold(0_u32, |mixed, byte| mixed * 31 + u32::from(byte))
        % 97;
    let lane = |lane: u32| noise(Vec3::new(at.x * 3.0, at.y * 3.0, (kind * 5 + lane) as f32));

    float(vec![lane(0), lane(1), lane(2), lane(3)])
}

fn picture_of(held: &Held) -> Evaluated<&str> {
    match held {
        Held::Picture(name) => Ok(name),
        held => Err(format!("{held:?} is no picture")),
    }
}

fn leaned(met: &Met, relief: &Held, strength: f32) -> Evaluated<Held> {
    let relief = relief.numbers()?;
    let slope = (Vec2::new(relief[0], relief[1]) * 2.0 - 1.0) * strength;
    let up = (1.0 - slope.dot(slope)).max(0.0).sqrt().max(1e-3);

    Ok(three(
        (met.tangent * slope.x + met.bitangent * slope.y + met.normal * up).normalize_or_zero(),
    ))
}

fn leant_against(met: &Met, own_slope: Vec3) -> Vec3 {
    (met.normal - own_slope + met.normal * own_slope.dot(met.normal)).normalize_or_zero()
}

fn sides(met: &Met, stands: Vec3, faces: Vec3, turns: f32, is_of_its_own: bool) -> Held {
    let at = |one: f32, other: f32| spot_of(met, Vec2::new(one, other) * turns);
    let squared = faces * faces * faces * faces;
    let shares = squared / squared.element_sum().max(1e-6);

    record([
        ("x", at(stands.z, stands.y)),
        ("y", at(stands.x, stands.z)),
        ("z", at(stands.x, stands.y)),
        ("shares", three(shares)),
        ("isOfItsOwn", super::flag(is_of_its_own)),
    ])
}

fn of_sides(sides: &Held, picture: &str) -> Evaluated<[Held; 3]> {
    let at = |side: &str| -> Evaluated<Held> {
        Ok(read(picture, sides.field(side)?.field("at")?.pair()?))
    };

    Ok([at("x")?, at("y")?, at("z")?])
}

fn spot_method(held: &Held, method: &str, given: &[Held]) -> Evaluated<Held> {
    let lane = |name: &str| held.field(name)?.pair();
    let (at, over, under) = (lane("at")?, lane("over")?, lane("under")?);
    let level = held.field("level")?.first()?;

    Ok(match (method, given) {
        ("scaled", [times]) => {
            let times = times.numbers()?;
            let times = Vec2::new(times[0], times.get(1).copied().unwrap_or(times[0]));

            spot(
                at * times,
                over * times,
                under * times,
                level * (times.x * times.y).abs().sqrt(),
            )
        }

        ("moved", [by]) => spot(at + by.pair()?, over, under, level),

        ("turned", [radians]) => {
            let (sine, cosine) = radians.first()?.sin_cos();

            let turn =
                |of: Vec2| Vec2::new(cosine * of.x - sine * of.y, sine * of.x + cosine * of.y);

            spot(turn(at), turn(over), turn(under), level)
        }

        ("width", []) => one(if level < 0.0 {
            over.length().max(under.length())
        } else {
            level
        }),

        _ => return Err(format!("spot.{method}() is not run here")),
    })
}

fn place_method(met: &Met, method: &str, given: &[Held]) -> Evaluated<Held> {
    let number = |nth: usize| given[nth].first();

    Ok(match (method, given.len()) {
        ("own", 0) => three(met.own),
        ("ownNormal", 0) => three(met.normal),
        ("varied", 0) => three(met.own + (met.thing % 97) as f32 * 1.7),
        ("metresAcross", 0) => one(met.across),
        ("chance", 0) => one(scattered(Vec3::new((met.thing % 8191) as f32, 7.0, 3.0))),
        ("tint", 0) => float(met.tint.to_vec()),
        ("set", 1) => spot_of(met, met.spot * (1.0 + number(0)?) + number(0)?),

        ("alongTurned", 1) => {
            let (sine, cosine) = number(0)?.to_radians().sin_cos();

            three(met.tangent * cosine + met.bitangent * sine)
        }

        ("leantAgainst", 1) => three(leant_against(met, given[0].vector()?)),
        ("leaned", 2) => leaned(met, &given[0], number(1)?)?,

        ("facedBy", 2) => {
            let toward = met.from_the_eye.normalize_or_zero();
            let faces = given[0].vector()?.dot(toward).abs().clamp(0.0, 1.0);

            two(Vec2::new(faces, (1.0 - faces).powf(number(1)?.max(0.0))))
        }

        ("ofTheWorld", 1) => sides(met, met.world, met.normal, number(0)?, false),
        ("ofItsOwn", 1) => sides(met, met.own, met.normal, number(0)?, true),
        ("stepped", 1) => Held::Place(Box::new(met.stepped(number(0)? as usize))),

        ("raisedBy", 4) => three(met.raised([number(0)?, number(1)?, number(2)?], number(3)?)),

        _ => return Err(format!("place.{method}() is not run here")),
    })
}

pub fn method(receiver: &Held, method: &str, given: &[Held]) -> Evaluated<Held> {
    match (receiver, method, given) {
        (Held::Place(met), _, _) => place_method(met, method, given),

        (Held::Picture(picture), "at" | "reliefAt", [spot]) => {
            Ok(read(picture, spot.field("at")?.pair()?))
        }

        (Held::Record(_), "read", [picture]) => {
            let [x, y, z] = of_sides(receiver, picture_of(picture)?)?;
            let shares = receiver.field("shares")?.vector()?;

            each(&[x, y, z], |of| {
                of[0] * shares.x + of[1] * shares.y + of[2] * shares.z
            })
        }

        (Held::Record(_), "leaned", [Held::Place(met), relief, strength]) => {
            let [x, y, z] = of_sides(receiver, picture_of(relief)?)?;
            let shares = receiver.field("shares")?.vector()?;
            let slope = |held: &Held, share: f32| -> Evaluated<Vec2> {
                Ok((held.pair()? * 2.0 - 1.0) * Vec2::new(1.0, -1.0) * share)
            };

            let (x, y, z) = (
                slope(&x, shares.x)?,
                slope(&y, shares.y)?,
                slope(&z, shares.z)?,
            );

            let leans = Vec3::new(y.x + z.x, x.y + z.y, x.x + y.y) * strength.first()?;

            Ok(three(if receiver.field("isOfItsOwn")?.first()? != 0.0 {
                leant_against(met, -leans)
            } else {
                (met.normal + leans - met.normal * leans.dot(met.normal)).normalize_or_zero()
            }))
        }

        (Held::Record(_), _, _) => spot_method(receiver, method, given),
        _ => Err(format!("{method}() of {receiver:?} is not run here")),
    }
}

pub fn surfaced() -> Held {
    record([
        ("colour", three(Vec3::splat(0.5))),
        ("metal", one(0.0)),
        ("roughness", one(0.6)),
        ("reflectance", one(0.04)),
        ("occlusion", one(1.0)),
        ("normal", three(Vec3::ZERO)),
        ("glow", three(Vec3::ZERO)),
        ("alpha", one(1.0)),
        ("letsThrough", one(0.0)),
        ("sheen", three(Vec3::ZERO)),
        ("sheenRoughness", one(0.5)),
        ("seeps", one(0.0)),
        ("seepsMillimetres", three(Vec3::splat(10.0))),
        ("seepsForward", one(0.0)),
        ("coat", one(0.0)),
        ("coatRoughness", one(0.05)),
        ("coatNormal", three(Vec3::ZERO)),
        ("grain", one(0.0)),
        ("grainAlong", three(Vec3::ZERO)),
    ])
}

fn surface_of(met: &Met) -> Held {
    let mut surface = surfaced();

    if let Held::Record(fields) = &mut surface {
        fields.insert("normal".to_owned(), three(met.normal));
        fields.insert("coatNormal".to_owned(), three(met.normal));
        fields.insert("grainAlong".to_owned(), three(met.tangent));
    }

    surface
}

fn written_over(mut surface: Held, given: &[Held]) -> Evaluated<Held> {
    let Held::Record(fields) = &mut surface else {
        return Err("no surface".to_owned());
    };

    for (name, value) in [
        "colour",
        "metal",
        "roughness",
        "reflectance",
        "occlusion",
        "normal",
        "glow",
    ]
    .into_iter()
    .zip(given)
    {
        let wide = fields.get(name).ok_or("no field")?.numbers()?.len();
        let numbers = value.numbers()?;

        let value = (0..wide)
            .map(|at| numbers.get(at).copied().unwrap_or(numbers[0]))
            .collect();

        fields.insert(name.to_owned(), float(value));
    }

    Ok(surface)
}

fn layered(under: &Held, over: &Held, share: f32) -> Evaluated<Held> {
    let (Held::Record(under), Held::Record(over)) = (under, over) else {
        return Err("layers that are no surfaces".to_owned());
    };
    let share = share.clamp(0.0, 1.0);
    let mut found = under.clone();

    for (name, held) in &mut found {
        let other = over.get(name).ok_or("no field")?;
        let mixed = each(&[held.clone(), other.clone()], |of| {
            of[0] + (of[1] - of[0]) * share
        })?;

        *held = if name == "normal" {
            three(mixed.vector()?.normalize_or_zero())
        } else {
            mixed
        };
    }

    Ok(Held::Record(found))
}

fn divided(one: f32, other: f32) -> f32 {
    if other == 0.0 { 0.0 } else { one / other }
}

fn remapped(value: f32, from: Vec2, to: Vec2, is_held: bool) -> f32 {
    let share = divided(value - from.x, from.y - from.x);
    let share = if is_held {
        share.clamp(0.0, 1.0)
    } else {
        share
    };

    to.x + (to.y - to.x) * share
}

fn ramped(at: f32, is_eased: bool, stops: &Held) -> Evaluated<Held> {
    let Held::Many(stops) = stops else {
        return Err("a ramp of no stops".to_owned());
    };
    let stops: Vec<&[f32]> = stops.iter().map(Held::numbers).collect::<Result<_, _>>()?;
    let colour = |stop: &[f32]| Vec3::new(stop[1], stop[2], stop[3]);

    let mut found = colour(stops[0]);

    for pair in stops.windows(2) {
        let [before, stop] = [pair[0], pair[1]];

        let share = divided(at - before[0], stop[0] - before[0]).clamp(0.0, 1.0);
        let share = if stop[0] > before[0] {
            share
        } else {
            f32::from(u8::from(at >= stop[0]))
        };
        let share = if is_eased {
            share * share * (3.0 - 2.0 * share)
        } else {
            share
        };

        found = found.lerp(colour(stop), share);
    }

    Ok(three(found))
}

fn length(numbers: &[f32]) -> f32 {
    numbers.iter().map(|part| part * part).sum::<f32>().sqrt()
}

pub fn call(name: &str, given: &[Held]) -> Evaluated<Held> {
    let at = |nth: usize| given[nth].first();

    match (name, given.len()) {
        ("Surface", 1) => match &given[0] {
            Held::Place(met) => Ok(surface_of(met)),
            _ => Err("a surface of no place".to_owned()),
        },
        ("surfaced", 7) => written_over(surfaced(), given),
        ("layered", 3) => layered(&given[0], &given[1], at(2)?),
        ("remapped", 4) => Ok(one(remapped(
            at(0)?,
            given[1].pair()?,
            given[2].pair()?,
            at(3)? != 0.0,
        ))),
        ("ramped", 3) => ramped(at(0)?, at(1)? != 0.0, &given[2]),
        ("divided", 2) => each(given, |of| divided(of[0], of[1])),
        ("remainder", 2) => each(given, |of| of[0] - of[1] * divided(of[0], of[1]).floor()),
        ("powered", 2) => each(
            given,
            |of| {
                if of[0] > 0.0 { of[0].powf(of[1]) } else { 0.0 }
            },
        ),
        ("radians", 1) => each(given, |of| of[0].to_radians()),
        ("abs", 1) => each(given, |of| of[0].abs()),
        ("sign", 1) => each(given, |of| if of[0] == 0.0 { 0.0 } else { of[0].signum() }),
        ("saturate", 1) => each(given, |of| of[0].clamp(0.0, 1.0)),
        ("floor", 1) => each(given, |of| of[0].floor()),
        ("ceil", 1) => each(given, |of| of[0].ceil()),
        ("round", 1) => each(given, |of| of[0].round()),
        ("trunc", 1) => each(given, |of| of[0].trunc()),
        ("frac", 1) => each(given, |of| of[0] - of[0].floor()),
        ("sin", 1) => each(given, |of| of[0].sin()),
        ("cos", 1) => each(given, |of| of[0].cos()),
        ("tan", 1) => each(given, |of| of[0].tan()),
        ("atan2", 2) => each(given, |of| of[0].atan2(of[1])),
        ("sqrt", 1) => each(given, |of| of[0].sqrt()),
        ("exp", 1) => each(given, |of| of[0].exp()),
        ("log", 1) => each(given, |of| of[0].ln()),
        ("min", 2) => each(given, |of| of[0].min(of[1])),
        ("max", 2) => each(given, |of| of[0].max(of[1])),
        ("pow", 2) => each(given, |of| of[0].powf(of[1])),
        ("step", 2) => each(given, |of| f32::from(u8::from(of[1] >= of[0]))),
        ("fmod", 2) => each(given, |of| of[0] % of[1]),
        ("clamp", 3) => each(given, |of| of[0].max(of[1]).min(of[2])),
        ("lerp", 3) => each(given, |of| of[0] + (of[1] - of[0]) * of[2]),
        ("smoothstep", 3) => each(given, |of| smoothstep(of[0], of[1], of[2])),
        ("length", 1) => Ok(one(length(given[0].numbers()?))),
        ("dot", 2) => Ok(one(given[0]
            .numbers()?
            .iter()
            .zip(given[1].numbers()?)
            .map(|(a, b)| a * b)
            .sum())),
        ("cross", 2) => Ok(three(given[0].vector()?.cross(given[1].vector()?))),

        ("normalize", 1) => {
            let numbers = given[0].numbers()?;
            let long = length(numbers);

            Ok(float(
                numbers
                    .iter()
                    .map(|part| if long > 0.0 { part / long } else { 0.0 })
                    .collect(),
            ))
        }

        ("scattered", 1) => Ok(one(scattered(given[0].vector()?))),
        ("noise", 1) => Ok(one(noise(given[0].vector()?))),
        ("rough", 2) => Ok(one(grained(given[0].vector()?, at(1)? as u32, 0.0))),
        ("grained", 3) => Ok(one(grained(given[0].vector()?, at(1)? as u32, at(2)?))),
        ("celled", 1) => Ok(three(celled(given[0].vector()?))),
        (other, many) => Err(format!("{other} of {many} is not run here")),
    }
}
