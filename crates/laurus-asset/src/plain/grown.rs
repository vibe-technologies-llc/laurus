use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    io::Cursor,
};

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde_json::{Value, json};

use super::{Built, Held, UNSIGNED_INT, as_one_file};

const HUES: u32 = 8;
const PIXELS_A_HUE: u32 = 4;
const ALONG_A_HUE: u32 = 32;
const GOLDEN_TURN: f32 = 2.399_963;

const BLADES: u32 = 620;
const ROUND_A_TUFT: f32 = 0.62;
const BENDS_OF_A_BLADE: u32 = 4;
const HEIGHTS_OF_BLADES: [f32; 2] = [0.14, 0.42];
const WIDTHS_OF_BLADES: [f32; 2] = [0.004, 0.0085];

const NEEDLES_OF_A_SHOOT: u32 = 11;
const WIDTH_OF_A_NEEDLE: f32 = 0.016;
const LENGTHS_OF_NEEDLES: [f32; 2] = [0.07, 0.11];

const SUBDIVIDED: u32 = 4;
const DENTS: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    Grass,
    Bush,
    Broadleaf,
    Conifer,
    Stone,
}

struct Chance(u64);

#[derive(Clone, Copy)]
struct Tint {
    foot: [f32; 3],
    tip: [f32; 3],
    strays: f32,
}

struct Part {
    built: Built,
    tint: Tint,
    roughness: f32,
    lets_through: f32,
}

#[derive(Clone, Copy)]
struct Twig {
    from: Vec3,
    toward: Vec3,
    length: f32,
    round: f32,
}

struct Habit {
    orders: u32,
    bends: u32,
    sides: u32,
    parts: [u32; 2],
    begins_at: f32,
    opens: [f32; 2],
    shorter: [f32; 2],
    thinner: f32,
    wanders: f32,
    rises: f32,
    leaves: u32,
    size_of_a_leaf: f32,
}

struct Wood {
    bark: Built,
    leaves: Built,
    middle: Vec3,
}

impl Chance {
    fn one(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mut mixed = self.0;

        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;

        (mixed >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn between(&mut self, [least, most]: [f32; 2]) -> f32 {
        least + (most - least) * self.one()
    }

    fn any_way(&mut self) -> Vec3 {
        let up = self.one() * 2.0 - 1.0;
        let (x, z) = (self.one() * TAU).sin_cos();
        let aside = (1.0 - up * up).sqrt();

        Vec3::new(x * aside, up, z * aside)
    }

    fn hue(&mut self) -> f32 {
        ((self.one() * HUES as f32).floor() + 0.5) / HUES as f32
    }
}

impl Tint {
    fn picture(&self, chance: &mut Chance) -> Vec<u8> {
        let strays: Vec<[f32; 3]> = (0..HUES)
            .map(|_| {
                let light = 1.0 + (chance.one() * 2.0 - 1.0) * self.strays;
                let warm = (chance.one() * 2.0 - 1.0) * self.strays * 0.5;

                [light * (1.0 + warm), light, light * (1.0 - warm)]
            })
            .collect();

        let pixels: Vec<u8> = (0..ALONG_A_HUE)
            .flat_map(|row| (0..HUES * PIXELS_A_HUE).map(move |column| (row, column)))
            .flat_map(|(row, column)| {
                let along = 1.0 - (row as f32 + 0.5) / ALONG_A_HUE as f32;
                let strays = strays[(column / PIXELS_A_HUE) as usize];

                [0, 1, 2].map(|part| {
                    let colour = self.foot[part] + (self.tip[part] - self.foot[part]) * along;

                    ((colour * strays[part]).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8
                })
            })
            .collect();
        let mut bytes = Cursor::new(Vec::new());

        let mut encoder = png::Encoder::new(&mut bytes, HUES * PIXELS_A_HUE, ALONG_A_HUE);

        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);

        if let Ok(mut writer) = encoder.write_header() {
            writer.write_image_data(&pixels).ok();
        }

        bytes.into_inner()
    }
}

fn tuft(chance: &mut Chance) -> Built {
    let mut built = Built::default();

    for blade in 0..BLADES {
        let out = (blade as f32 / BLADES as f32).sqrt();
        let around = blade as f32 * GOLDEN_TURN + chance.one();

        let root = Vec3::new(around.cos(), 0.0, around.sin()) * out * ROUND_A_TUFT;
        let way = around + (chance.one() - 0.5) * 2.4;
        let outward = Vec3::new(way.cos(), 0.0, way.sin());
        let aside = Vec3::new(-outward.z, 0.0, outward.x);
        let tall = chance.between(HEIGHTS_OF_BLADES) * (1.0 - 0.3 * out);
        let droops = chance.between([0.25, 1.1]) * (0.4 + 0.6 * out);
        let wide = chance.between(WIDTHS_OF_BLADES);
        let hue = chance.hue();

        let place = |along: f32| {
            root + (outward * droops * along * along
                + Vec3::Y * (along - 0.28 * droops * along * along * along))
                * tall
        };
        let mut before: Option<[u32; 2]> = None;

        for bend in 0..=BENDS_OF_A_BLADE {
            let along = bend as f32 / BENDS_OF_A_BLADE as f32;
            let at = place(along);
            let run = (place(along + 0.05) - place(along - 0.05)).normalize_or(Vec3::Y);
            let normal = (aside.cross(run).normalize_or(outward) + Vec3::Y * 0.7).normalize();
            let within = Vec2::new(hue, 1.0 - along);

            if bend == BENDS_OF_A_BLADE {
                let tip = built.corner(at, normal, within);

                if let Some([left, right]) = before {
                    built.indices.extend([left, right, tip]);
                }
            } else {
                let half = aside * wide * 0.5 * (1.0 - along * along * 0.75);
                let now = [
                    built.corner(at - half, (normal - aside * 0.35).normalize(), within),
                    built.corner(at + half, (normal + aside * 0.35).normalize(), within),
                ];

                if let Some([left, right]) = before {
                    built.quad([left, right, now[1], now[0]]);
                }

                before = Some(now);
            }
        }
    }

    built
}

impl Wood {
    fn grows(&mut self, twig: Twig, habit: &Habit, order: u32, chance: &mut Chance) {
        let sides = (habit.sides >> order).max(3);
        let bends = (habit.bends >> order).max(2);
        let hue = chance.hue();
        let mut places = Vec::with_capacity(bends as usize + 1);
        let mut toward = twig.toward;
        let mut at = twig.from;

        for bend in 0..=bends {
            let along = bend as f32 / bends as f32;

            places.push((at, toward, twig.round * (1.0 - 0.72 * along)));
            toward = (toward
                + chance.any_way() * habit.wanders
                + Vec3::Y * habit.rises * (order.min(2) as f32) * 0.5)
                .normalize_or(toward);
            at += toward * twig.length / bends as f32;
        }

        let mut before: Option<u32> = None;

        for (number, (at, toward, round)) in places.iter().enumerate() {
            let first = toward.any_orthonormal_vector();
            let second = toward.cross(first);
            let ring = self.bark.places.len() as u32;

            for side in 0..=sides {
                let (sine, cosine) = (side as f32 / sides as f32 * TAU).sin_cos();

                let out = first * cosine + second * sine;

                self.bark.corner(
                    *at + out * *round,
                    out,
                    Vec2::new(hue, number as f32 / bends as f32),
                );
            }

            if let Some(before) = before {
                for side in 0..sides {
                    self.bark.quad([
                        before + side,
                        before + side + 1,
                        ring + side + 1,
                        ring + side,
                    ]);
                }
            }

            before = Some(ring);
        }

        let on_it = |along: f32| {
            let along = along.clamp(0.0, 1.0) * bends as f32;
            let index = (along as usize).min(bends as usize - 1);
            let (from, way, _) = places[index];
            let (to, ..) = places[index + 1];

            (from.lerp(to, along - index as f32), way)
        };

        if order >= habit.orders {
            self.leafs(habit, &on_it, chance);

            return;
        }

        let [fewest, most] = habit.parts;

        let parts = (fewest + (chance.one() * (most - fewest + 1) as f32) as u32) >> order.min(1);
        let begins_at = if order == 0 { habit.begins_at } else { 0.25 };
        let turn = chance.one() * TAU;

        for part in 0..parts {
            let along = begins_at
                + (1.0 - begins_at) * (part as f32 + 0.4 + chance.one() * 0.5) / parts as f32;
            let (from, way) = on_it(along);
            let around = Quat::from_axis_angle(way, turn + part as f32 * GOLDEN_TURN);
            let opens = chance.between(habit.opens);

            let aside = around * way.any_orthonormal_vector();

            let shorter = chance.between(habit.shorter) * (1.15 - 0.6 * (along - begins_at));

            self.grows(
                Twig {
                    from,
                    toward: (way * opens.cos() + aside * opens.sin()).normalize_or(aside),
                    length: twig.length * shorter,
                    round: twig.round * (1.0 - 0.72 * along) * habit.thinner,
                },
                habit,
                order + 1,
                chance,
            );
        }
    }

    fn leafs(&mut self, habit: &Habit, on_it: &dyn Fn(f32) -> (Vec3, Vec3), chance: &mut Chance) {
        for leaf in 0..habit.leaves {
            let (at, way) = on_it((leaf as f32 + chance.one()) / habit.leaves as f32);

            let out = (way * 0.4
                + chance.any_way()
                + (at - self.middle).normalize_or(Vec3::Y) * 0.6
                + Vec3::Y * 0.2)
                .normalize_or(Vec3::Y);
            let size = habit.size_of_a_leaf * chance.between([0.65, 1.25]);
            let face = (chance.any_way() + Vec3::Y * 0.9)
                .reject_from_normalized(out)
                .normalize_or(out.any_orthonormal_vector());

            self.leaf(at, out, face, size, chance.hue());
        }
    }

    fn needled(&mut self, at: Vec3, out: Vec3, length: f32, chance: &mut Chance) {
        let aside = out.any_orthonormal_vector();
        let hue = chance.hue();
        let turn = chance.one() * TAU;

        for needle in 0..NEEDLES_OF_A_SHOOT {
            let along = needle as f32 / (NEEDLES_OF_A_SHOOT - 1) as f32;
            let around = Quat::from_axis_angle(out, turn + needle as f32 * GOLDEN_TURN) * aside;

            let way = (out * (0.55 + along) + around * 0.75).normalize_or(out);
            let wide = way.cross(around).normalize_or(aside) * WIDTH_OF_A_NEEDLE;
            let root = at + out * length * along * 0.75;

            let normal = (around + (at - self.middle).normalize_or(Vec3::Y) * 0.6 + Vec3::Y * 0.3)
                .normalize_or(around);

            let corners = [
                (root - wide * 0.5, 0.0),
                (root + wide * 0.5, 0.0),
                (root + way * chance.between(LENGTHS_OF_NEEDLES), 1.0),
            ]
            .map(|(place, along)| {
                self.leaves
                    .corner(place, normal, Vec2::new(hue, 1.0 - along))
            });

            self.leaves.indices.extend(corners);
        }
    }

    fn leaf(&mut self, at: Vec3, out: Vec3, face: Vec3, size: f32, hue: f32) {
        let aside = out.cross(face) * size * 0.3;
        let around = (at - self.middle).normalize_or(Vec3::Y);
        let softened = |normal: Vec3| (normal + around * 0.8).normalize_or(normal);

        let [root, left, right, tip] = [
            (Vec3::ZERO, face, 1.0),
            (
                out * size * 0.45 - aside + face * size * 0.08,
                face * 2.0 + aside / size,
                0.55,
            ),
            (
                out * size * 0.45 + aside + face * size * 0.08,
                face * 2.0 - aside / size,
                0.55,
            ),
            (out * size - face * size * 0.1, face, 0.0),
        ]
        .map(|(from, normal, along)| {
            self.leaves.corner(
                at + from,
                softened(normal.normalize_or(face)),
                Vec2::new(hue, along),
            )
        });

        self.leaves
            .indices
            .extend([root, right, tip, root, tip, left]);
    }
}

fn wooden(habit: &Habit, twig: Twig, middle: Vec3, chance: &mut Chance) -> [Built; 2] {
    let mut wood = Wood {
        bark: Built::default(),
        leaves: Built::default(),
        middle,
    };

    wood.grows(twig, habit, 0, chance);

    [wood.bark, wood.leaves]
}

fn conifer(chance: &mut Chance) -> [Built; 2] {
    const TALL: f32 = 13.0;
    const WHORLS: u32 = 34;
    const BARE_BELOW: f32 = 0.11;
    const SHOOTS_A_METRE: f32 = 54.0;

    let mut wood = Wood {
        bark: Built::default(),
        leaves: Built::default(),
        middle: Vec3::Y * TALL * 0.4,
    };
    let alone = |sides, bends, wanders| Habit {
        orders: 0,
        bends,
        sides,
        parts: [0, 0],
        begins_at: 1.0,
        opens: [0.0; 2],
        shorter: [0.0; 2],
        thinner: 1.0,
        wanders,
        rises: 0.0,
        leaves: 0,
        size_of_a_leaf: 0.0,
    };

    wood.grows(
        Twig {
            from: Vec3::NEG_Y * 0.3,
            toward: Vec3::Y,
            length: TALL + 0.3,
            round: 0.19,
        },
        &alone(10, 12, 0.012),
        0,
        chance,
    );

    for whorl in 0..WHORLS {
        let along = BARE_BELOW
            + (1.0 - BARE_BELOW) * ((whorl as f32 + chance.one() * 0.6) / WHORLS as f32).powf(0.92);
        let boughs = if along > 0.9 { 4 } else { 6 };
        let turn = whorl as f32 * GOLDEN_TURN;
        let reach = (1.0 - along).powf(0.8) * 2.9 + 0.16;

        for bough in 0..boughs {
            let around = turn + (bough as f32 + chance.one() * 0.5) / boughs as f32 * TAU;
            let way =
                Vec3::new(around.cos(), 0.35 - 0.75 * (1.0 - along), around.sin()).normalize();
            let length = reach * chance.between([0.72, 1.1]);
            let from = Vec3::Y * along * TALL;

            wood.grows(
                Twig {
                    from,
                    toward: way,
                    length,
                    round: 0.008 + length * 0.007,
                },
                &alone(4, 3, 0.02),
                0,
                chance,
            );

            let across = way.cross(Vec3::Y).normalize_or(Vec3::X);
            let shoots = (length * SHOOTS_A_METRE) as u32;

            for shoot in 0..shoots {
                let along_it = 0.12 + 0.88 * (shoot as f32 + chance.one()) / shoots as f32;
                let spread = (1.0 - along_it) * length * 0.36 + 0.07;
                let aside = (chance.one() * 2.0 - 1.0) * spread;

                let sinks = aside.abs() * 0.32 + along_it * along_it * length * 0.06;
                let at = from + way * length * along_it + across * aside - Vec3::Y * sinks;

                let out = (way * 0.8
                    + across * aside.signum() * 0.8
                    + Vec3::Y * chance.between([-0.15, 0.35])
                    + chance.any_way() * 0.25)
                    .normalize();

                wood.needled(at, out, chance.between([0.14, 0.24]), chance);
            }
        }
    }

    [wood.bark, wood.leaves]
}

fn stone(chance: &mut Chance) -> Built {
    let golden = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut built = Built::default();
    let mut places: Vec<Vec3> = [
        [-1.0, golden, 0.0],
        [1.0, golden, 0.0],
        [-1.0, -golden, 0.0],
        [1.0, -golden, 0.0],
        [0.0, -1.0, golden],
        [0.0, 1.0, golden],
        [0.0, -1.0, -golden],
        [0.0, 1.0, -golden],
        [golden, 0.0, -1.0],
        [golden, 0.0, 1.0],
        [-golden, 0.0, -1.0],
        [-golden, 0.0, 1.0],
    ]
    .map(|place| Vec3::from(place).normalize())
    .to_vec();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..SUBDIVIDED {
        let mut between = HashMap::new();

        let mut middle = |one: u32, other: u32| {
            *between
                .entry([one.min(other), one.max(other)])
                .or_insert_with(|| {
                    places.push((places[one as usize] + places[other as usize]).normalize());

                    places.len() as u32 - 1
                })
        };

        faces = faces
            .into_iter()
            .flat_map(|[a, b, c]| {
                let [ab, bc, ca] = [middle(a, b), middle(b, c), middle(c, a)];

                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }

    let flattened: Vec<(Vec3, f32)> = (0..DENTS)
        .map(|_| (chance.any_way(), chance.between([0.55, 0.9])))
        .collect();
    let stretched = Vec3::new(
        chance.between([0.8, 1.15]),
        chance.between([0.55, 0.8]),
        chance.between([0.7, 1.0]),
    );
    let turned = chance.any_way();

    for place in &mut places {
        let rough =
            (place.dot(turned) * 23.0).sin() * (place.yzx().dot(turned) * 19.0).sin() * 0.008
                + (place.zxy().dot(turned) * 53.0).sin() * (place.dot(turned) * 47.0).cos() * 0.004;
        let away = flattened
            .iter()
            .map(|(toward, reach)| {
                let faces = place.dot(*toward);

                if faces > 0.05 {
                    reach / faces
                } else {
                    f32::MAX
                }
            })
            .fold(1.0, f32::min);

        *place = *place * (away + rough) * stretched * 0.5;
    }

    let mut normals = vec![Vec3::ZERO; places.len()];

    for [a, b, c] in &faces {
        let [one, two, three] = [a, b, c].map(|corner| places[*corner as usize]);

        let crossed = (two - one).cross(three - one);

        for corner in [a, b, c] {
            normals[*corner as usize] += crossed;
        }
    }

    for (place, normal) in places.iter().zip(&normals) {
        let normal = normal.normalize_or(Vec3::Y);
        let within = Vec2::new(
            ((place.dot(turned) * 2.0 + 1.0) * 0.5).clamp(0.1, 0.9),
            0.5 - normal.y * 0.45,
        );

        built.corner(*place, normal, within);
    }

    built.indices = faces.into_iter().flatten().collect();

    built
}

impl Plant {
    pub const ALL: [Self; 5] = [
        Self::Grass,
        Self::Bush,
        Self::Broadleaf,
        Self::Conifer,
        Self::Stone,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Grass => "grass",
            Self::Bush => "bush",
            Self::Broadleaf => "broadleaf",
            Self::Conifer => "conifer",
            Self::Stone => "stone",
        }
    }

    fn parts(self, chance: &mut Chance) -> Vec<Part> {
        const BARK: Tint = Tint {
            foot: [0.085, 0.062, 0.045],
            tip: [0.13, 0.1, 0.075],
            strays: 0.2,
        };

        let grown = |[bark, leaves]: [Built; 2], tint, lets_through| {
            vec![
                Part {
                    built: bark,
                    tint: BARK,
                    roughness: 0.95,
                    lets_through: 0.0,
                },
                Part {
                    built: leaves,
                    tint,
                    roughness: 0.62,
                    lets_through,
                },
            ]
        };

        match self {
            Self::Grass => vec![Part {
                built: tuft(chance),
                tint: Tint {
                    foot: [0.035, 0.06, 0.012],
                    tip: [0.17, 0.23, 0.05],
                    strays: 0.35,
                },
                roughness: 0.6,
                lets_through: 0.4,
            }],

            Self::Bush => grown(
                wooden(
                    &Habit {
                        orders: 2,
                        bends: 8,
                        sides: 6,
                        parts: [14, 18],
                        begins_at: 0.04,
                        opens: [0.35, 1.2],
                        shorter: [0.8, 1.5],
                        thinner: 0.62,
                        wanders: 0.16,
                        rises: 0.12,
                        leaves: 30,
                        size_of_a_leaf: 0.075,
                    },
                    Twig {
                        from: Vec3::NEG_Y * 0.1,
                        toward: Vec3::Y,
                        length: 0.8,
                        round: 0.03,
                    },
                    Vec3::Y * 0.35,
                    chance,
                ),
                Tint {
                    foot: [0.04, 0.07, 0.018],
                    tip: [0.09, 0.14, 0.035],
                    strays: 0.3,
                },
                0.45,
            ),

            Self::Broadleaf => grown(
                wooden(
                    &Habit {
                        orders: 3,
                        bends: 14,
                        sides: 14,
                        parts: [16, 20],
                        begins_at: 0.3,
                        opens: [0.55, 1.2],
                        shorter: [0.36, 0.55],
                        thinner: 0.56,
                        wanders: 0.1,
                        rises: 0.1,
                        leaves: 15,
                        size_of_a_leaf: 0.17,
                    },
                    Twig {
                        from: Vec3::NEG_Y * 0.3,
                        toward: Vec3::Y,
                        length: 7.6,
                        round: 0.24,
                    },
                    Vec3::Y * 4.8,
                    chance,
                ),
                Tint {
                    foot: [0.045, 0.085, 0.018],
                    tip: [0.1, 0.16, 0.035],
                    strays: 0.28,
                },
                0.45,
            ),

            Self::Conifer => grown(
                conifer(chance),
                Tint {
                    foot: [0.018, 0.04, 0.02],
                    tip: [0.045, 0.085, 0.035],
                    strays: 0.28,
                },
                0.2,
            ),

            Self::Stone => vec![Part {
                built: stone(chance),
                tint: Tint {
                    foot: [0.11, 0.1, 0.09],
                    tip: [0.27, 0.26, 0.24],
                    strays: 0.12,
                },
                roughness: 0.92,
                lets_through: 0.0,
            }],
        }
    }

    pub fn as_glb(self, number: u32) -> Vec<u8> {
        let mut chance =
            Chance(u64::from(number).wrapping_mul(0x2545_f491_4f6c_dd1d) ^ PI.to_bits() as u64);

        let parts = self.parts(&mut chance);
        let mut held = Held::default();
        let mut primitives = Vec::new();
        let mut materials = Vec::new();
        let mut pictures = Vec::new();

        for (index, part) in parts.iter().enumerate() {
            let built = &part.built;
            let reach = built
                .places
                .iter()
                .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |reach, place| {
                    [reach[0].min(*place), reach[1].max(*place)]
                });

            let picture = held.view(&part.tint.picture(&mut chance));
            let places = held.floats("VEC3", &built.places, Vec3::to_array);
            let normals = held.floats("VEC3", &built.normals, Vec3::to_array);
            let within = held.floats("VEC2", &built.within, Vec2::to_array);
            let indices = held.accessor(
                UNSIGNED_INT,
                "SCALAR",
                built.indices.len(),
                built.indices.iter().flat_map(|index| index.to_le_bytes()),
            );

            held.accessors[places]["min"] = json!(reach[0].to_array());
            held.accessors[places]["max"] = json!(reach[1].to_array());

            pictures.push(json!({ "bufferView": picture, "mimeType": "image/png" }));
            primitives.push(json!({
                "attributes": { "POSITION": places, "NORMAL": normals, "TEXCOORD_0": within },
                "indices": indices,
                "material": index,
            }));
            materials.push(json!({
                "name": format!("{} {}", self.name(), index + 1),
                "doubleSided": true,
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": index },
                    "metallicFactor": 0.0,
                    "roughnessFactor": part.roughness,
                },
                "extensions": {
                    "KHR_materials_diffuse_transmission": {
                        "diffuseTransmissionFactor": part.lets_through,
                        "diffuseTransmissionColorTexture": { "index": index },
                    },
                },
            }));
        }

        let textures: Vec<Value> = (0..parts.len())
            .map(|index| json!({ "source": index, "sampler": 0 }))
            .collect();
        let document = json!({
            "asset": { "version": "2.0", "generator": "laurus" },
            "extensionsUsed": ["KHR_materials_diffuse_transmission"],
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": self.name(), "mesh": 0 }],
            "meshes": [{ "name": self.name(), "primitives": primitives }],
            "materials": materials,
            "textures": textures,
            "samplers": [{ "magFilter": 9729, "minFilter": 9987 }],
            "images": pictures,
        });

        as_one_file(document, held)
    }
}
