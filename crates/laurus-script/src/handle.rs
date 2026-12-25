#[cfg(test)]
mod tests;

use crate::verb::{Gives, Takes};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Made,
    Read,
    ReadAndSet,
    Called,
    Operator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: &'static str,
    pub way: Way,
    pub takes: &'static [(&'static str, Takes)],
    pub gives: Gives,
    pub says: &'static str,
    pub example: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    pub name: &'static str,
    pub says: &'static str,
    pub members: &'static [Member],
}

const OTHER: (&str, Takes) = ("other", Takes::Vector);
const OTHER_ENTITY: (&str, Takes) = ("other", Takes::Entity);
const BY: &[(&str, Takes)] = &[("by", Takes::Number)];
const TO: &[(&str, Takes)] = &[("to", Takes::Number)];

const ENTITY: Handle = Handle {
    name: "entity",
    says: "An entity of the world: me, what find and make give, what touches. Every part it has is read by its name, as me.lamp, which is () where it has none; a part is put there as a table of its fields, as another's part, or taken away as ().",
    members: &[
        Member {
            name: "id",
            way: Way::Read,
            takes: &[],
            gives: Gives::OrNothing(&Gives::Text),
            says: "The id it is known by, or () when it has none.",
            example: "print(me.id);",
        },
        Member {
            name: "name",
            way: Way::ReadAndSet,
            takes: &[("to", Takes::Text)],
            gives: Gives::OrNothing(&Gives::Text),
            says: "The name it is shown by, which () takes away.",
            example: "me.name = \"the gate\";",
        },
        Member {
            name: "parent",
            way: Way::ReadAndSet,
            takes: &[("to", Takes::EntityOrNothing)],
            gives: Gives::OrNothing(&Gives::Entity),
            says: "What it hangs from, or (); never the scene, nor anything below it.",
            example: "let lamp = make();\n\nlamp.parent = me;",
        },
        Member {
            name: "children",
            way: Way::Read,
            takes: &[],
            gives: Gives::List(&Gives::Entity),
            says: "What hangs from it, in the order it stands in the scene, then what has no id.",
            example: "for child in me.children {\n    print(child.id);\n}",
        },
        Member {
            name: "==",
            way: Way::Operator,
            takes: &[OTHER_ENTITY],
            gives: Gives::Flag,
            says: "Whether two handles are the same entity.",
            example: "let is_gate = me == find(\"door\");",
        },
        Member {
            name: "!=",
            way: Way::Operator,
            takes: &[OTHER_ENTITY],
            gives: Gives::Flag,
            says: "Whether two handles are not the same entity.",
            example: "let is_other = me != find(\"door\");",
        },
    ],
};

const PART: Handle = Handle {
    name: "part",
    says: "A part of an entity, as me.lamp gives it. Each field is read and set by its name, with the refusals a scene file meets; a field that may be nothing is () when it is.",
    members: &[],
};

const VECTOR: Handle = Handle {
    name: "vector",
    says: "Three numbers: a place in metres, a way to go, a velocity. Places of parts and what stands_at gives are vectors.",
    members: &[
        Member {
            name: "vec",
            way: Way::Made,
            takes: &[
                ("x", Takes::Number),
                ("y", Takes::Number),
                ("z", Takes::Number),
            ],
            gives: Gives::Vector,
            says: "Makes a vector of three numbers.",
            example: "let up = vec(0, 1, 0);",
        },
        Member {
            name: "x",
            way: Way::ReadAndSet,
            takes: TO,
            gives: Gives::Number,
            says: "How far across, to the right.",
            example: "let at = stands_at(me);\n\nat.x += 1.0;",
        },
        Member {
            name: "y",
            way: Way::ReadAndSet,
            takes: TO,
            gives: Gives::Number,
            says: "How far up.",
            example: "let at = stands_at(me);\n\nat.y = 0.0;",
        },
        Member {
            name: "z",
            way: Way::ReadAndSet,
            takes: TO,
            gives: Gives::Number,
            says: "How far back, toward who looks from the front.",
            example: "let at = stands_at(me);\n\nat.z -= 1.0;",
        },
        Member {
            name: "length",
            way: Way::Called,
            takes: &[],
            gives: Gives::Number,
            says: "How long it is.",
            example: "let speed = velocity(me).length();",
        },
        Member {
            name: "normalized",
            way: Way::Called,
            takes: &[],
            gives: Gives::Vector,
            says: "The same way, one long; nothing stays nothing.",
            example: "let ahead = faces(me).normalized();",
        },
        Member {
            name: "dot",
            way: Way::Called,
            takes: &[OTHER],
            gives: Gives::Number,
            says: "The dot product: how far one goes along the other.",
            example: "let ahead = faces(me).dot(vec(0, 0, -1)) > 0.5;",
        },
        Member {
            name: "cross",
            way: Way::Called,
            takes: &[OTHER],
            gives: Gives::Vector,
            says: "The cross product: square to both.",
            example: "let right = faces(me).cross(vec(0, 1, 0));",
        },
        Member {
            name: "distance_to",
            way: Way::Called,
            takes: &[OTHER],
            gives: Gives::Number,
            says: "How far it is to another place.",
            example: "let near = stands_at(me).distance_to(vec(0, 0, 0)) < 2.0;",
        },
        Member {
            name: "flat",
            way: Way::Called,
            takes: &[],
            gives: Gives::Vector,
            says: "The same with no height.",
            example: "let along_the_ground = faces(me).flat();",
        },
        Member {
            name: "bearing",
            way: Way::Called,
            takes: &[],
            gives: Gives::Number,
            says: "Degrees it turns from ahead toward the right, as a place's bearing is.",
            example: "me.place.bearing = vec(1, 0, -1).bearing();",
        },
        Member {
            name: "pitch",
            way: Way::Called,
            takes: &[],
            gives: Gives::Number,
            says: "Degrees it rises from level, as a place's pitch is.",
            example: "me.place.pitch = vec(0, 1, -1).pitch();",
        },
        Member {
            name: "turned",
            way: Way::Called,
            takes: &[("about", Takes::Vector), ("degrees", Takes::Number)],
            gives: Gives::Vector,
            says: "So many degrees round about a way, clockwise seen from where it points, so about up turns to the right as bearings do.",
            example: "let aside = faces(me).turned(vec(0, 1, 0), 30);",
        },
        Member {
            name: "toward",
            way: Way::Called,
            takes: &[OTHER, ("share", Takes::Number)],
            gives: Gives::Vector,
            says: "So much of the way from it to another, 0 being itself and 1 the other.",
            example: "me.place.at = stands_at(me).toward(vec(0, 0, 0), 0.1);",
        },
        Member {
            name: "+",
            way: Way::Operator,
            takes: &[OTHER],
            gives: Gives::Vector,
            says: "Adds two vectors.",
            example: "let above = stands_at(me) + vec(0, 2, 0);",
        },
        Member {
            name: "-",
            way: Way::Operator,
            takes: &[OTHER],
            gives: Gives::Vector,
            says: "Takes one vector from another.",
            example: "let between = stands_at(me) - vec(0, 0, -2);",
        },
        Member {
            name: "-",
            way: Way::Operator,
            takes: &[],
            gives: Gives::Vector,
            says: "Turns a vector round.",
            example: "let back = -faces(me);",
        },
        Member {
            name: "*",
            way: Way::Operator,
            takes: BY,
            gives: Gives::Vector,
            says: "Makes a vector so many times as long, the number on either side.",
            example: "let ahead = faces(me) * 3;",
        },
        Member {
            name: "/",
            way: Way::Operator,
            takes: BY,
            gives: Gives::Vector,
            says: "Makes a vector shorter by so many times.",
            example: "let half = stands_at(me) / 2;",
        },
        Member {
            name: "==",
            way: Way::Operator,
            takes: &[OTHER],
            gives: Gives::Flag,
            says: "Whether two vectors are the same.",
            example: "let still = velocity(me) == vec(0, 0, 0);",
        },
        Member {
            name: "!=",
            way: Way::Operator,
            takes: &[OTHER],
            gives: Gives::Flag,
            says: "Whether two vectors are not the same.",
            example: "let moves = velocity(me) != vec(0, 0, 0);",
        },
    ],
};

pub const HANDLES: [Handle; 3] = [ENTITY, PART, VECTOR];
