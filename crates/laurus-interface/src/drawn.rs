use std::f32::consts::FRAC_PI_2;

use bevy_ecs::entity::Entity;

use crate::{
    filled::{Region, Ring},
    laid::Rect,
    pictures::{Cut, PictureId},
    shadow::{Blurred, MOST_ROUND_OF_A_SHADOW, Side},
    sheet::{Form, Full, Sheet, Spot},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub at: [f32; 2],
    pub within: [f32; 2],
    pub colour: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Sheet,
    Picture(PictureId),
    Eye(Entity),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub first_index: u32,
    pub indices: u32,
    pub from: Source,
    pub ahead: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub runs: Vec<Run>,
    ahead: Option<f32>,
    cut: Option<Rect>,
    rounded_by: Vec<Rounding>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rounding {
    from: [f32; 2],
    to: [f32; 2],
    radius: f32,
}

const TURNED_OVER: [[bool; 2]; 4] = [[false, false], [true, false], [false, true], [true, true]];

impl Drawn {
    pub fn clear(&mut self) {
        self.corners.clear();
        self.indices.clear();
        self.runs.clear();
        self.ahead = None;
        self.cut = None;
        self.rounded_by.clear();
    }

    pub const fn is_cut_to(&mut self, cut: Option<Rect>) {
        self.cut = cut;
    }

    pub fn is_rounded_by(&mut self, outlines: impl IntoIterator<Item = (Rect, f32)>) {
        self.rounded_by.clear();
        self.rounded_by.extend(
            outlines
                .into_iter()
                .filter_map(|(rect, round)| Rounding::of(&rect, round)),
        );
    }

    pub const fn stands(&mut self, ahead: Option<f32>) {
        self.ahead = ahead;
    }

    fn run(&mut self, from: Source) -> &mut Run {
        let goes_on = self
            .runs
            .last()
            .is_some_and(|run| run.from == from && run.ahead == self.ahead);

        if !goes_on {
            self.runs.push(Run {
                first_index: self.indices.len() as u32,
                indices: 0,
                from,
                ahead: self.ahead,
            });
        }

        let last = self.runs.len() - 1;

        &mut self.runs[last]
    }

    pub fn turned_picture(
        &mut self,
        from: Source,
        (cut, regions): (&Cut, Option<&[Region]>),
        (middle, toward): ([f32; 2], [f32; 2]),
        colour: [f32; 4],
    ) {
        let [across, down] = [[-toward[1], toward[0]], [-toward[0], -toward[1]]];

        let turned = |at: [f32; 2]| {
            let [x, y] = [0, 1].map(|axis| at[axis] - middle[axis]);

            [0, 1].map(|axis| middle[axis] + across[axis] * x + down[axis] * y)
        };

        for piece in pieces_of(cut, regions, colour) {
            let around: Vec<Pinned> = piece
                .into_iter()
                .map(|pinned| Pinned {
                    at: turned(pinned.at),
                    ..pinned
                })
                .collect();

            self.fan(from, &around_cut_to(self.cut.as_ref(), around));
        }
    }

    fn fan(&mut self, from: Source, around: &[Pinned]) {
        if !self
            .rounded_by
            .iter()
            .any(|rounding| rounding.has_a_corner_under(around))
        {
            return self.fan_as_it_is(from, around);
        }

        let pieces = self
            .rounded_by
            .iter()
            .fold(vec![around.to_vec()], |pieces, rounding| {
                pieces
                    .into_iter()
                    .flat_map(|piece| rounding.cuts(piece))
                    .collect()
            });

        for piece in pieces {
            self.fan_as_it_is(from, &piece);
        }
    }

    fn fan_as_it_is(&mut self, from: Source, around: &[Pinned]) {
        let triangles = around.len().saturating_sub(2) as u32;

        if triangles == 0 {
            return;
        }

        self.run(from).indices += 3 * triangles;

        let first = self.corners.len() as u32;

        self.corners.extend(around.iter().map(|pinned| Corner {
            at: pinned.at,
            within: pinned.within,
            colour: pinned.colour,
        }));
        self.indices
            .extend((1..=triangles).flat_map(|next| [first, first + next, first + next + 1]));
    }

    pub fn picture(
        &mut self,
        from: Source,
        (cut, regions): (&Cut, Option<&[Region]>),
        colour: [f32; 4],
    ) {
        if regions.is_some() {
            for piece in pieces_of(cut, regions, colour) {
                self.fan(from, &around_cut_to(self.cut.as_ref(), piece));
            }

            return;
        }

        let corners = |rect: &Rect| [rect.at, [0, 1].map(|axis| rect.at[axis] + rect.size[axis])];

        self.four_of(from, corners(&cut.rect), corners(&cut.within), colour);
    }

    pub fn ring(&mut self, ring: &Ring, colour: [f32; 4], sheet: &mut Sheet) -> Result<(), Full> {
        let steps = ring.steps();

        if steps == 0 || colour == [0.0; 4] {
            return Ok(());
        }

        let Some(blank) = sheet.spot(Form::Blank, || None)? else {
            return Ok(());
        };
        let within = [0, 1].map(|axis| {
            (blank.at[axis] as f32 + blank.size[axis] as f32 / 2.0) / sheet.across() as f32
        });

        let between = f32::midpoint(ring.inner, ring.outer);
        let inner = ring.inner.max(0.0);

        let solid_from = if inner > 0.0 {
            (inner + HALF_A_PIXEL).min(between)
        } else {
            0.0
        };
        let bands = [
            ((inner - HALF_A_PIXEL).max(0.0), solid_from, [CLEAR, colour]),
            (
                solid_from,
                (ring.outer - HALF_A_PIXEL).max(between),
                [colour, colour],
            ),
            (
                (ring.outer - HALF_A_PIXEL).max(between),
                ring.outer + HALF_A_PIXEL,
                [colour, CLEAR],
            ),
        ];

        for step in 0..steps {
            for (from, to, [inside, outside]) in bands {
                if to <= from {
                    continue;
                }

                let pinned = |step: usize, reach: f32, colour: [f32; 4]| Pinned {
                    at: ring.at(step, reach),
                    within,
                    colour,
                };
                let around = vec![
                    pinned(step, from, inside),
                    pinned(step, to, outside),
                    pinned(step + 1, to, outside),
                    pinned(step + 1, from, inside),
                ];

                self.fan(Source::Sheet, &around_cut_to(self.cut.as_ref(), around));
            }
        }

        Ok(())
    }

    pub fn wedge(
        &mut self,
        corners: [[f32; 2]; 3],
        colour: [f32; 4],
        sheet: &mut Sheet,
    ) -> Result<(), Full> {
        let Some(blank) = sheet
            .spot(Form::Blank, || None)?
            .filter(|_| colour != [0.0; 4])
        else {
            return Ok(());
        };
        let within = [0, 1].map(|axis| {
            (blank.at[axis] as f32 + blank.size[axis] as f32 / 2.0) / sheet.across() as f32
        });
        let middle =
            [0, 1].map(|axis| corners.iter().map(|corner| corner[axis]).sum::<f32>() / 3.0);

        let outward = corners.map(|corner| {
            let along = [0, 1].map(|axis| corner[axis] - middle[axis]);
            let long = along[0].hypot(along[1]).max(f32::MIN_POSITIVE);

            [0, 1].map(|axis| corner[axis] + along[axis] / long)
        });
        let pinned = |at: [f32; 2], colour: [f32; 4]| Pinned { at, within, colour };

        self.fan(
            Source::Sheet,
            &around_cut_to(
                self.cut.as_ref(),
                corners.map(|corner| pinned(corner, colour)).to_vec(),
            ),
        );

        for (one, other) in [(0, 1), (1, 2), (2, 0)] {
            let edge = vec![
                pinned(corners[one], colour),
                pinned(outward[one], CLEAR),
                pinned(outward[other], CLEAR),
                pinned(corners[other], colour),
            ];

            self.fan(Source::Sheet, &around_cut_to(self.cut.as_ref(), edge));
        }

        Ok(())
    }

    fn four(&mut self, at: [[f32; 2]; 2], within: [[f32; 2]; 2], colour: [f32; 4]) {
        self.four_of(Source::Sheet, at, within, colour);
    }

    fn four_of(
        &mut self,
        from: Source,
        at: [[f32; 2]; 2],
        within: [[f32; 2]; 2],
        colour: [f32; 4],
    ) {
        let Some((at, within)) = cut_to(self.cut.as_ref(), at, within) else {
            return;
        };

        let around = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[x, y]: [usize; 2]| Pinned {
            at: [at[x][0], at[y][1]],
            within: [within[x][0], within[y][1]],
            colour,
        });

        if self
            .rounded_by
            .iter()
            .any(|rounding| rounding.has_a_corner_under(&around))
        {
            return self.fan(from, &around);
        }

        self.run(from).indices += 6;

        let first = self.corners.len() as u32;

        for [x, y] in [[0, 0], [1, 0], [0, 1], [1, 1]] {
            self.corners.push(Corner {
                at: [at[x][0], at[y][1]],
                within: [within[x][0], within[y][1]],
                colour,
            });
        }

        self.indices
            .extend([0, 1, 2, 2, 1, 3].map(|corner| first + corner));
    }

    pub fn spot(&mut self, spot: &Spot, at: [i32; 2], colour: [f32; 4], sheet: &Sheet) {
        let from = [0, 1].map(|axis| (at[axis] + spot.offset[axis]) as f32);
        let to = [0, 1].map(|axis| from[axis] + spot.size[axis] as f32);

        self.four([from, to], spread(spot, sheet, [false; 2]), colour);
    }

    pub fn shadow(
        &mut self,
        rect: &Rect,
        Cast { blur, at, round }: Cast,
        colour: [f32; 4],
        sheet: &mut Sheet,
    ) -> Result<(), Full> {
        let from = [0, 1].map(|axis| rect.at[axis].round() + at[axis].round());
        let size =
            [0, 1].map(|axis| (rect.at[axis] + rect.size[axis]).round() - rect.at[axis].round());

        let to = [0, 1].map(|axis| from[axis] + size[axis]);

        if size.iter().any(|side| *side <= 0.0) || colour == [0.0; 4] || blur <= 0.0 {
            return Ok(());
        }

        let radius = corner_radius(round.min(MOST_ROUND_OF_A_SHADOW), size) as u32;
        let spread = Blurred::spread_of(blur);
        let reach = Blurred::reach_of(spread);

        let is_out_of_sight = self.cut.as_ref().is_some_and(|cut| {
            (0..2).any(|axis| {
                from[axis] - reach as f32 >= cut.at[axis] + cut.size[axis]
                    || to[axis] + reach as f32 <= cut.at[axis]
            })
        });

        if is_out_of_sight {
            return Ok(());
        }

        let sides = size.map(|side| {
            if side > (2 * (radius + reach)) as f32 {
                Side::Open
            } else {
                Side::Whole(side as u32)
            }
        });
        let blurred = Blurred {
            radius,
            spread,
            sides,
        };

        let Some(spot) = sheet.spot(Form::Shadow(blurred), || None)? else {
            return Ok(());
        };

        let across = sheet.across() as f32;
        let [columns, rows] =
            [0, 1].map(|axis| slices_of(sides[axis], &blurred, from[axis], to[axis]));

        for row in &rows {
            for column in &columns {
                let [left, right] = column.screen;
                let [top, bottom] = row.screen;

                if right <= left || bottom <= top {
                    continue;
                }

                let within = [0, 1].map(|end| {
                    [
                        (spot.at[0] as f32 + column.texels[end]) / across,
                        (spot.at[1] as f32 + row.texels[end]) / across,
                    ]
                });

                self.four([[left, top], [right, bottom]], within, colour);
            }
        }

        Ok(())
    }

    pub fn edge(
        &mut self,
        rect: &Rect,
        (round, thick): (f32, f32),
        colour: [f32; 4],
        sheet: &mut Sheet,
    ) -> Result<(), Full> {
        let from = rect.at.map(f32::round);
        let to = [0, 1].map(|axis| (rect.at[axis] + rect.size[axis]).round());

        let [wide, high] = [0, 1].map(|axis| to[axis] - from[axis]);

        if wide <= 0.0 || high <= 0.0 || colour == [0.0; 4] {
            return Ok(());
        }

        if 2.0 * thick >= wide.min(high) {
            return self.rounded(rect, round, colour, sheet);
        }

        let Some(blank) = sheet.spot(Form::Blank, || None)? else {
            return Ok(());
        };
        let middle = [0, 1].map(|axis| {
            (blank.at[axis] as f32 + blank.size[axis] as f32 / 2.0) / sheet.across() as f32
        });
        let radius = corner_radius(round, [wide, high]);

        let side = if radius >= 1.0 {
            let side = radius.max(thick);
            let form = Form::Ring {
                radius: radius as u32,
                thick: thick as u32,
            };

            let Some(corner) = sheet.spot(form, || None)? else {
                return Ok(());
            };

            for turned in TURNED_OVER {
                let start = [0, 1].map(|axis| {
                    if turned[axis] {
                        to[axis] - side
                    } else {
                        from[axis]
                    }
                });

                self.four(
                    [start, start.map(|start| start + side)],
                    spread(&corner, sheet, turned),
                    colour,
                );
            }

            side
        } else {
            0.0
        };

        let inner = [from[0] + side, to[0] - side];
        let down = [from[1] + side.max(thick), to[1] - side.max(thick)];

        for [start, end] in [
            [[inner[0], from[1]], [inner[1], from[1] + thick]],
            [[inner[0], to[1] - thick], [inner[1], to[1]]],
            [[from[0], down[0]], [from[0] + thick, down[1]]],
            [[to[0] - thick, down[0]], [to[0], down[1]]],
        ] {
            if end[0] > start[0] && end[1] > start[1] {
                self.four([start, end], [middle; 2], colour);
            }
        }

        Ok(())
    }

    pub fn rounded(
        &mut self,
        rect: &Rect,
        radius: f32,
        colour: [f32; 4],
        sheet: &mut Sheet,
    ) -> Result<(), Full> {
        let from = rect.at.map(f32::round);
        let to = [0, 1].map(|axis| (rect.at[axis] + rect.size[axis]).round());

        let [wide, high] = [0, 1].map(|axis| to[axis] - from[axis]);

        if wide <= 0.0 || high <= 0.0 || colour == [0.0; 4] {
            return Ok(());
        }

        let Some(blank) = sheet.spot(Form::Blank, || None)? else {
            return Ok(());
        };
        let middle = [0, 1].map(|axis| {
            (blank.at[axis] as f32 + blank.size[axis] as f32 / 2.0) / sheet.across() as f32
        });
        let radius = radius.min(wide / 2.0).min(high / 2.0).floor();
        let corner = if radius >= 1.0 {
            sheet.spot(
                Form::Rounded {
                    radius: radius as u32,
                },
                || None,
            )?
        } else {
            None
        };
        let Some(corner) = corner else {
            self.four([from, to], [middle; 2], colour);

            return Ok(());
        };

        for turned in TURNED_OVER {
            let start = [0, 1].map(|axis| {
                if turned[axis] {
                    to[axis] - radius
                } else {
                    from[axis]
                }
            });

            self.four(
                [start, start.map(|start| start + radius)],
                spread(&corner, sheet, turned),
                colour,
            );
        }

        let inner = [from[0] + radius, to[0] - radius];

        for [start, end] in [
            [[inner[0], from[1]], [inner[1], from[1] + radius]],
            [[from[0], from[1] + radius], [to[0], to[1] - radius]],
            [[inner[0], to[1] - radius], [inner[1], to[1]]],
        ] {
            if end[0] > start[0] && end[1] > start[1] {
                self.four([start, end], [middle; 2], colour);
            }
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub blur: f32,
    pub at: [f32; 2],
    pub round: f32,
}

struct Slice {
    screen: [f32; 2],
    texels: [f32; 2],
}

fn corner_radius(round: f32, size: [f32; 2]) -> f32 {
    round.min(size[0] / 2.0).min(size[1] / 2.0).floor().max(0.0)
}

fn slices_of(side: Side, blurred: &Blurred, from: f32, to: f32) -> Vec<Slice> {
    let reach = blurred.reach() as f32;

    let whole = |screen: [f32; 2], texels: [f32; 2]| Slice { screen, texels };

    let Side::Open = side else {
        let long = to - from + 2.0 * reach;

        return vec![whole([from - reach, to + reach], [0.0, long])];
    };

    let corner = blurred.radius as f32 + reach;
    let long = corner + reach;
    let last = long - HALF_A_PIXEL;

    vec![
        whole([from - reach, from + corner], [0.0, long]),
        whole([from + corner, to - corner], [last, last]),
        whole([to - corner, to + reach], [long, 0.0]),
    ]
}

type Ends = [[f32; 2]; 2];

const CLEAR: [f32; 4] = [0.0; 4];
const HALF_A_PIXEL: f32 = 0.5;
const PIXELS_A_STEP_OF_A_CORNER: f32 = 4.0;
const FEWEST_STEPS_OF_A_CORNER: usize = 2;
const MOST_STEPS_OF_A_CORNER: usize = 32;
const LEAST_AREA_DRAWN_TWICE_OVER: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pinned {
    at: [f32; 2],
    within: [f32; 2],
    colour: [f32; 4],
}

impl Pinned {
    fn on_the_way_to(&self, other: &Self, share: f32) -> Self {
        let between = |one: [f32; 2], other: [f32; 2]| {
            [0, 1].map(|axis| one[axis] + (other[axis] - one[axis]) * share)
        };

        Self {
            at: between(self.at, other.at),
            within: between(self.within, other.within),
            colour: [0, 1, 2, 3]
                .map(|part| self.colour[part] + (other.colour[part] - self.colour[part]) * share),
        }
    }
}

fn kept_where(around: Vec<Pinned>, inside: impl Fn(&Pinned) -> f32) -> Vec<Pinned> {
    let mut kept = Vec::with_capacity(around.len() + 1);

    for (index, pinned) in around.iter().enumerate() {
        let next = &around[(index + 1) % around.len()];
        let [here, there] = [inside(pinned), inside(next)];

        if here >= 0.0 {
            kept.push(*pinned);
        }

        if (here >= 0.0) != (there >= 0.0) {
            kept.push(pinned.on_the_way_to(next, here / (here - there)));
        }
    }

    kept
}

fn around_cut_to(cut: Option<&Rect>, around: Vec<Pinned>) -> Vec<Pinned> {
    let Some(cut) = cut else {
        return around;
    };
    let sides = [0, 1].into_iter().flat_map(|axis| {
        [
            (axis, 1.0, cut.at[axis].round()),
            (axis, -1.0, -(cut.at[axis] + cut.size[axis]).round()),
        ]
    });

    sides.fold(around, |around, (axis, sign, least)| {
        kept_where(around, |pinned| pinned.at[axis] * sign - least)
    })
}

impl Rounding {
    pub(crate) fn of(rect: &Rect, round: f32) -> Option<Self> {
        if round < 1.0 {
            return None;
        }

        let from = rect.at.map(f32::round);
        let to = [0, 1].map(|axis| (rect.at[axis] + rect.size[axis]).round());

        let radius = corner_radius(round, [0, 1].map(|axis| to[axis] - from[axis]));

        (radius >= 1.0).then_some(Self { from, to, radius })
    }

    fn middles(&self) -> [[f32; 2]; 2] {
        [
            [0, 1].map(|axis| self.from[axis] + self.radius),
            [0, 1].map(|axis| self.to[axis] - self.radius),
        ]
    }

    fn past_the_middles(&self, at: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let [low, high] = self.middles();

        let nearest = [0, 1].map(|axis| at[axis].clamp(low[axis], high[axis]));

        (nearest, [0, 1].map(|axis| at[axis] - nearest[axis]))
    }

    pub(crate) fn cuts_away(&self, at: [f32; 2]) -> bool {
        let (_, [across, down]) = self.past_the_middles(at);

        across != 0.0 && down != 0.0 && across.hypot(down) > self.radius
    }

    pub(crate) fn nearest_short_of_the_arc(&self, at: [f32; 2], short: f32) -> [f32; 2] {
        let (nearest, past) = self.past_the_middles(at);
        let reach = self.radius - short;
        let long = past[0].hypot(past[1]);

        if past.contains(&0.0) || long <= reach {
            return at;
        }

        [0, 1].map(|axis| nearest[axis] + past[axis] * reach / long)
    }

    fn has_a_corner_under(&self, around: &[Pinned]) -> bool {
        let reach = self.radius;
        let [least, most] = [f32::min, f32::max].map(|farther| {
            around
                .iter()
                .map(|pinned| pinned.at)
                .reduce(|one, other| [0, 1].map(|axis| farther(one[axis], other[axis])))
                .unwrap_or_default()
        });

        let reaches_an_end = |axis: usize| {
            least[axis] < self.from[axis] + reach || most[axis] > self.to[axis] - reach
        };

        reaches_an_end(0) && reaches_an_end(1)
    }

    fn cuts(&self, piece: Vec<Pinned>) -> Vec<Vec<Pinned>> {
        if !self.has_a_corner_under(&piece) {
            return vec![piece];
        }

        let [low, high] = self.middles();

        let between = |piece: Vec<Pinned>, axis: usize| {
            let past_the_first = kept_where(piece, |pinned| pinned.at[axis] - low[axis]);

            kept_where(past_the_first, |pinned| high[axis] - pinned.at[axis])
        };
        let mut pieces = vec![
            between(piece.clone(), 0),
            between(kept_where(piece.clone(), |pinned| low[0] - pinned.at[0]), 1),
            between(
                kept_where(piece.clone(), |pinned| pinned.at[0] - high[0]),
                1,
            ),
        ];

        let corners = [
            ([low[0], low[1]], [-1.0, -1.0]),
            ([high[0], low[1]], [1.0, -1.0]),
            ([high[0], high[1]], [1.0, 1.0]),
            ([low[0], high[1]], [-1.0, 1.0]),
        ];

        for (middle, outward) in corners {
            let beyond = [0, 1].into_iter().fold(piece.clone(), |piece, axis| {
                kept_where(piece, |pinned| {
                    (pinned.at[axis] - middle[axis]) * outward[axis]
                })
            });

            if covers_nothing(&beyond) {
                continue;
            }

            self.cuts_a_corner(&beyond, (middle, outward), &mut pieces);
        }

        pieces.retain(|piece| !covers_nothing(piece));
        pieces
    }

    fn cuts_a_corner(
        &self,
        beyond: &[Pinned],
        (middle, outward): ([f32; 2], [f32; 2]),
        into: &mut Vec<Vec<Pinned>>,
    ) {
        let steps = ((FRAC_PI_2 * self.radius / PIXELS_A_STEP_OF_A_CORNER).ceil() as usize)
            .clamp(FEWEST_STEPS_OF_A_CORNER, MOST_STEPS_OF_A_CORNER);
        let turn = FRAC_PI_2 / steps as f32;

        let toward = |angle: f32| {
            let (down, across) = angle.sin_cos();

            [across * outward[0], down * outward[1]]
        };
        let at = |step: usize, reach: f32| {
            let way = toward(turn * step as f32);

            [0, 1].map(|axis| middle[axis] + way[axis] * reach)
        };
        let [inner, outer] = [self.radius - HALF_A_PIXEL, self.radius + HALF_A_PIXEL];

        let core: Vec<[f32; 2]> = std::iter::once(middle)
            .chain((0..=steps).map(|step| at(step, inner)))
            .collect();

        into.push(kept_within(beyond.to_vec(), &core));

        for step in 0..steps {
            let edge = [
                at(step, inner),
                at(step, outer),
                at(step + 1, outer),
                at(step + 1, inner),
            ];
            let way = toward(turn * (step as f32 + 0.5));
            let shortened = (turn / 2.0).cos();

            let covered = |at: [f32; 2]| {
                let out = (at[0] - middle[0]) * way[0] + (at[1] - middle[1]) * way[1];

                (outer - out / shortened).clamp(0.0, 1.0)
            };
            let faded = kept_within(beyond.to_vec(), &edge)
                .into_iter()
                .map(|pinned| Pinned {
                    colour: pinned.colour.map(|part| part * covered(pinned.at)),
                    ..pinned
                })
                .collect();

            into.push(faded);
        }
    }
}

fn covers_nothing(around: &[Pinned]) -> bool {
    let doubled: f32 = around
        .iter()
        .zip(around.iter().cycle().skip(1))
        .map(|(one, next)| one.at[0] * next.at[1] - next.at[0] * one.at[1])
        .sum();

    around.len() < 3 || doubled.abs() < LEAST_AREA_DRAWN_TWICE_OVER
}

fn kept_within(around: Vec<Pinned>, region: &[[f32; 2]]) -> Vec<Pinned> {
    let count = region.len() as f32;
    let middle = [0, 1].map(|axis| region.iter().map(|at| at[axis]).sum::<f32>() / count);
    let beyond = |from: [f32; 2], to: [f32; 2], at: [f32; 2]| {
        (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
    };

    region
        .iter()
        .zip(region.iter().cycle().skip(1))
        .fold(around, |around, (from, to)| {
            let sign = beyond(*from, *to, middle).signum();

            kept_where(around, |pinned| sign * beyond(*from, *to, pinned.at))
        })
}

fn pieces_of(cut: &Cut, regions: Option<&[Region]>, colour: [f32; 4]) -> Vec<Vec<Pinned>> {
    let whole: Vec<Pinned> = [[0, 0], [1, 0], [1, 1], [0, 1]]
        .into_iter()
        .map(|corner: [u8; 2]| {
            let on = |rect: &Rect| {
                [0, 1].map(|axis| rect.at[axis] + rect.size[axis] * f32::from(corner[axis]))
            };

            Pinned {
                at: on(&cut.rect),
                within: on(&cut.within),
                colour,
            }
        })
        .collect();

    let Some(regions) = regions else {
        return vec![whole];
    };

    regions
        .iter()
        .map(|region| kept_within(whole.clone(), region))
        .filter(|piece| piece.len() >= 3)
        .collect()
}

fn cut_to(cut: Option<&Rect>, at: Ends, within: Ends) -> Option<(Ends, Ends)> {
    let Some(cut) = cut else {
        return Some((at, within));
    };

    let mut cut_at = at;
    let mut cut_within = within;

    for axis in [0, 1] {
        let (from, to) = (at[0][axis], at[1][axis]);
        let least = cut.at[axis].round();
        let most = (cut.at[axis] + cut.size[axis]).round();

        if to <= least || from >= most || to <= from {
            return None;
        }

        for end in [0, 1] {
            let kept = at[end][axis].clamp(least, most);
            let share = (kept - from) / (to - from);

            cut_at[end][axis] = kept;
            cut_within[end][axis] = within[0][axis] + (within[1][axis] - within[0][axis]) * share;
        }
    }

    Some((cut_at, cut_within))
}

fn spread(spot: &Spot, sheet: &Sheet, turned: [bool; 2]) -> [[f32; 2]; 2] {
    let across = sheet.across() as f32;
    let start = spot.at.map(|at| at as f32 / across);
    let end = [0, 1].map(|axis| (spot.at[axis] + spot.size[axis]) as f32 / across);

    let of = |axis: usize, is_the_end: bool| {
        if is_the_end == turned[axis] {
            start[axis]
        } else {
            end[axis]
        }
    };

    [[of(0, false), of(1, false)], [of(0, true), of(1, true)]]
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::{Drawn, Rounding, Source, cut_to};
    use crate::{
        laid::Rect,
        pictures::{Cut, PictureId},
        sheet::Sheet,
    };

    #[test]
    fn a_rounded_panel_covers_its_rectangle_and_nothing_twice() {
        let mut sheet = Sheet::default();
        let mut drawn = Drawn::default();
        let rect = Rect {
            at: [10.2, 20.0],
            size: [100.0, 60.0],
        };

        drawn
            .rounded(&rect, 12.0, [1.0; 4], &mut sheet)
            .expect("room");

        let area: f32 = drawn
            .corners
            .as_chunks::<4>()
            .0
            .iter()
            .map(|four| (four[3].at[0] - four[0].at[0]) * (four[3].at[1] - four[0].at[1]))
            .sum();

        assert_eq!(area, 6000.0);
        assert_eq!(drawn.corners[0].at, [10.0, 20.0]);
        assert_eq!(drawn.indices.len(), 7 * 6);
        assert!(
            drawn
                .corners
                .iter()
                .all(|corner| corner.within.iter().all(|part| (0.0..=1.0).contains(part)))
        );
    }

    #[test]
    fn what_reaches_over_the_edge_of_a_list_is_cut_there_with_its_picture() {
        let cut = Rect {
            at: [0.0, 10.0],
            size: [100.0, 20.0],
        };
        let whole = [[0.0; 2], [1.0; 2]];

        let cut_to = |at| cut_to(Some(&cut), at, whole);

        let cut_above = cut_to([[0.0, 0.0], [10.0, 20.0]]).expect("half of it");

        assert_eq!(
            cut_above,
            ([[0.0, 10.0], [10.0, 20.0]], [[0.0, 0.5], [1.0, 1.0]])
        );
        assert_eq!(
            cut_to([[0.0, 12.0], [10.0, 20.0]]),
            Some(([[0.0, 12.0], [10.0, 20.0]], whole))
        );
        assert_eq!(cut_to([[0.0, 30.0], [10.0, 40.0]]), None);
    }

    #[test]
    fn a_picture_that_is_turned_points_its_top_there_and_is_cut_as_any_other_is() {
        let of = Cut {
            rect: Rect {
                at: [10.0, 10.0],
                size: [20.0, 40.0],
            },
            within: Rect {
                at: [0.0; 2],
                size: [1.0; 2],
            },
        };
        let turned = |cut: Option<Rect>| {
            let mut drawn = Drawn::default();

            drawn.is_cut_to(cut);
            drawn.turned_picture(
                Source::Picture(PictureId(0)),
                (&of, None),
                ([20.0, 30.0], [1.0, 0.0]),
                [1.0; 4],
            );

            drawn
        };

        let whole = turned(None);
        let at: Vec<_> = whole.corners.iter().map(|corner| corner.at).collect();

        assert_eq!(at, [[40.0, 20.0], [40.0, 40.0], [0.0, 40.0], [0.0, 20.0]]);
        assert_eq!(whole.corners[1].within, [1.0, 0.0]);
        assert_eq!(whole.runs[0].indices, 6);

        let half = turned(Some(Rect {
            at: [20.0, 0.0],
            size: [100.0, 100.0],
        }));

        assert!(half.corners.iter().all(|corner| corner.at[0] >= 20.0));
        assert!(half.corners.iter().all(|corner| corner.within[1] <= 0.5));
        assert_eq!(half.corners.len(), 4);

        let nothing = turned(Some(Rect {
            at: [60.0, 0.0],
            size: [100.0, 100.0],
        }));

        assert!(nothing.indices.is_empty() && nothing.runs.is_empty());
    }

    fn a_panel_cut_by_round_corners(round: f32) -> Drawn {
        let mut sheet = Sheet::default();
        let mut drawn = Drawn::default();
        let outline = Rect {
            at: [10.0, 20.0],
            size: [100.0, 60.0],
        };

        drawn.is_rounded_by([(outline, round)]);
        drawn
            .rounded(&outline, 0.0, [1.0; 4], &mut sheet)
            .expect("room");

        drawn
    }

    #[test]
    fn what_is_cut_by_round_corners_lies_within_them_and_covers_them_once() {
        let round = 24.0;
        let drawn = a_panel_cut_by_round_corners(round);

        let beyond_the_middle_of_a_corner = |at: [f32; 2]| {
            let [x, y] = [0, 1].map(|axis| {
                let [from, to] = [[10.0, 20.0], [110.0, 80.0]].map(|end: [f32; 2]| end[axis]);

                (from + round - at[axis])
                    .max(at[axis] - (to - round))
                    .max(0.0)
            });

            x.hypot(y)
        };

        for corner in &drawn.corners {
            let far = beyond_the_middle_of_a_corner(corner.at);

            assert!(far <= round + 0.501, "{far}");
            assert!(corner.colour[3] == 1.0 || far >= round - 0.6, "{far}");
        }

        let covered: f32 = drawn
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| {
                let [one, two, three] = triangle.map(|index| drawn.corners[index as usize]);

                let [ahead, aside] =
                    [two, three].map(|to| [0, 1].map(|axis| to.at[axis] - one.at[axis]));

                let area = (ahead[0] * aside[1] - ahead[1] * aside[0]).abs() / 2.0;

                area * (one.colour[3] + two.colour[3] + three.colour[3]) / 3.0
            })
            .sum();
        let exactly = 6000.0 - (4.0 - PI) * round * round;

        assert!((covered - exactly).abs() < 10.0, "{covered} of {exactly}");
    }

    #[test]
    fn square_corners_have_no_rounding_to_hold_a_point_against() {
        let outline = Rect {
            at: [10.0, 20.0],
            size: [100.0, 60.0],
        };

        assert_eq!(Rounding::of(&outline, 0.0), None);
        assert_eq!(Rounding::of(&outline, 0.9), None);
        assert!(Rounding::of(&outline, 1.0).is_some());
    }

    #[test]
    fn square_corners_cut_nothing() {
        let drawn = a_panel_cut_by_round_corners(0.0);

        assert_eq!(drawn.corners.len(), 4);
        assert_eq!(drawn.indices.len(), 6);
    }

    #[test]
    fn what_is_clear_or_has_no_size_is_not_drawn() {
        let mut sheet = Sheet::default();
        let mut drawn = Drawn::default();
        let rect = Rect {
            at: [0.0; 2],
            size: [0.2, 60.0],
        };
        let whole = Rect {
            size: [10.0; 2],
            ..rect
        };

        drawn
            .rounded(&rect, 0.0, [1.0; 4], &mut sheet)
            .expect("room");
        drawn
            .rounded(&whole, 0.0, [0.0; 4], &mut sheet)
            .expect("room");

        assert_eq!(drawn, Drawn::default());
    }
}
