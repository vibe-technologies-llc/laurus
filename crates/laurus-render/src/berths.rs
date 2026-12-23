use std::sync::Arc;

use glam::{DVec3, Mat3, Vec3};
use laurus_vk::{Compute, Graph, Kept, Records};

use crate::{
    bodies::{Bodies, Cast, Posing},
    culling::{SLOTS_OF_A_GROUP, over_groups},
    error::Result,
    gpu::Gpu,
    lights::Glows,
    placings::{Edition, Placings},
    scene::Placing,
    shaders::{self, Change, Resettling, Sending, Stand, resettled, sent},
    world::{Stock, World},
};

const SHINES_AS_A_LAMP: u32 = 1 << 31;
const FEWEST_BERTHS: u32 = 64;
const STOOD_AS_IT_IS: u32 = 0;
const STOOD_NOWHERE: u32 = 1;
const STOOD_IN_ANOTHER_SHAPE: u32 = 2;
const SO_MANY_TIMES_TOO_MANY: u32 = 16;

#[derive(Default)]
pub struct Berths {
    table: Kept,
    shown: Option<Shown>,
}

#[derive(Clone)]
struct Shown {
    edition: Edition,
    stock: Stock,
    room: u32,
    slots: u32,
    glows: Arc<[(u32, Glows)]>,
    reshaped: u64,
}

#[derive(Clone, Copy)]
enum Table {
    Empty,
    Stays,
    Afresh,
    Resettled { from: u32, slots: u32 },
}

pub struct Sent {
    table: Table,
    changes: Vec<u8>,
    count: u32,
    slots_before: u32,
    shown: Shown,
}

#[derive(Clone, Copy)]
pub struct Berthed {
    pub berths: Records,
    pub stood_before: Option<Records>,
}

pub struct Sender {
    sent: Compute,
    resettled: Compute,
}

pub struct Dressed<'a> {
    pub world: &'a World,
    pub placings: &'a Placings,
    pub bodies: &'a Bodies,
    pub posing: &'a Posing,
    pub glows: &'a Arc<[(u32, Glows)]>,
}

pub fn within(place: DVec3) -> ([i32; 3], [f32; 3]) {
    let cell = place.floor();

    (
        cell.to_array().map(|part| part as i32),
        (place - cell).as_vec3().to_array(),
    )
}

const fn bytes_of(room: u32) -> u64 {
    room as u64 * size_of::<shaders::Berth>() as u64
}

const fn room_for(slots: u32) -> u32 {
    if slots == 0 {
        0
    } else if slots < FEWEST_BERTHS {
        FEWEST_BERTHS
    } else {
        slots.next_power_of_two()
    }
}

fn glows_of(glows: &[(u32, Glows)], slot: u32) -> Option<Glows> {
    glows
        .binary_search_by_key(&slot, |(of, _)| *of)
        .ok()
        .map(|at| glows[at].1)
}

fn glow_otherwise<'a>(
    now: &'a [(u32, Glows)],
    before: &'a [(u32, Glows)],
) -> impl Iterator<Item = u32> + use<'a> {
    let is_otherwise = |(slot, glows): &&(u32, Glows), among: &[(u32, Glows)]| {
        glows_of(among, *slot) != Some(*glows)
    };

    now.iter()
        .filter(move |one| is_otherwise(one, before))
        .chain(before.iter().filter(move |one| is_otherwise(one, now)))
        .map(|(slot, _)| *slot)
}

fn stand_of(placing: &Placing, cast: &Cast) -> Stand {
    let centre = placing.turned * Vec3::from(cast.grid.centre);
    let turned =
        placing.turned * Mat3::from_diagonal(Vec3::new(1.0, cast.high, 1.0) * cast.grid.half);
    let (cell, within) = within(placing.at + centre.as_dvec3());

    Stand {
        cell,
        within,
        turned: turned.to_cols_array_2d(),
        corners: cast.corners,
    }
}

impl Dressed<'_> {
    fn berth(&self, slot: u32, change: u32, at: u32) -> Result<shaders::Berth> {
        let Some(placing) = self.placings.get(slot) else {
            return Ok(shaders::Berth::ZEROED);
        };

        let mesh = self.world.mesh(placing.mesh)?;
        let cast = self.bodies.cast(self.world, placing, self.posing)?;
        let glows = glows_of(self.glows, slot).unwrap_or(Glows::NOT);

        Ok(shaders::Berth {
            stands: stand_of(placing, &cast),
            first_index: mesh.first_index(),
            indices: mesh.count,
            material: mesh.material,
            first_light: glows.first_light,
            boughs: glows.boughs,
            slot_among_the_boughs: glows.slot
                | if glows.is_kindled {
                    SHINES_AS_A_LAMP
                } else {
                    0
                },
            beside: mesh.beside(),
            stillness: placing.stillness.mask(),
            thing: placing.thing(),
            bottom: [cast.bottom as u32, (cast.bottom >> 32) as u32],
            box_centre: cast.over.centre.to_array(),
            box_halves: cast.over.half.to_array(),
            changed_at: at,
            change,
            clusters: mesh.clusters_word(),
        })
    }

    fn changes(&self, slots: &[u32], shown: Option<&Shown>, at: u32) -> Result<Vec<u8>> {
        let mut changes = Vec::with_capacity(slots.len() * size_of::<Change>());

        for (number, slot) in (0..).zip(slots.iter().copied()) {
            let stood = shown.filter(|shown| self.placings.has_stood_since(slot, &shown.edition));
            let is_reshaped = |shown: &Shown| {
                self.placings.get(slot).is_some_and(|placing| {
                    self.world.is_reshaped_since(placing.mesh, shown.reshaped)
                })
            };

            let was = match stood {
                None => STOOD_NOWHERE,
                Some(shown) if is_reshaped(shown) => STOOD_IN_ANOTHER_SHAPE,
                Some(_) => STOOD_AS_IT_IS,
            };
            let change = Change {
                berth: self.berth(slot, number, at)?,
                slot,
                was,
            };

            changes.extend(change.bytes());
        }

        Ok(changes)
    }
}

impl Berths {
    pub fn sends(&self, dressed: &Dressed<'_>, at: u32) -> Result<Sent> {
        let Dressed {
            world,
            placings,
            posing,
            glows,
            ..
        } = *dressed;

        let slots = placings.slots();
        let stock = world.stock();
        let enough = room_for(slots);

        let held = self
            .shown
            .as_ref()
            .filter(|shown| shown.stock.is_of_the_same_world(&stock) && enough > 0)
            .filter(|shown| self.table.holds_records_of(bytes_of(shown.room)))
            .and_then(|shown| Some((shown, placings.changed_since(&shown.edition)?)));

        let (table, room, changes, count) = match held {
            Some((shown, changed)) => {
                let mut changed: Vec<u32> = changed
                    .chain(posing.bent_anew.iter().copied())
                    .chain(posing.heaved_anew.iter().copied())
                    .chain(world.slots_reshaped_since(placings, shown.reshaped))
                    .collect();

                if !Arc::ptr_eq(&shown.glows, glows) {
                    changed
                        .extend(glow_otherwise(glows, &shown.glows).filter(|slot| *slot < slots));
                }

                changed.sort_unstable();
                changed.dedup();

                let is_settled = enough <= shown.room
                    && shown.room <= enough.saturating_mul(SO_MANY_TIMES_TOO_MANY);
                let (table, room) = if is_settled {
                    (Table::Stays, shown.room)
                } else {
                    let resettled = Table::Resettled {
                        from: shown.room,
                        slots: slots.min(shown.slots),
                    };

                    (resettled, enough)
                };

                (
                    table,
                    room,
                    dressed.changes(&changed, Some(shown), at)?,
                    changed.len(),
                )
            }

            None if enough == 0 => (Table::Empty, 0, Vec::new(), 0),

            None => {
                let all: Vec<u32> = (0..slots).collect();

                (
                    Table::Afresh,
                    enough,
                    dressed.changes(&all, None, at)?,
                    all.len(),
                )
            }
        };

        Ok(Sent {
            slots_before: match table {
                Table::Empty | Table::Afresh => 0,
                _ => self.shown.as_ref().map_or(0, |shown| shown.slots),
            },
            table,
            changes,
            count: count as u32,
            shown: Shown {
                edition: placings.edition(),
                stock,
                room,
                slots,
                glows: Arc::clone(glows),
                reshaped: world.reshaped(),
            },
        })
    }

    pub fn saw(&mut self, sent: Sent) {
        self.shown = Some(sent.shown);
    }
}

impl Sent {
    pub const fn slots(&self) -> u32 {
        self.shown.slots
    }

    pub const fn slots_before(&self) -> u32 {
        self.slots_before
    }

    pub const fn count(&self) -> u32 {
        self.count
    }
}

impl Sender {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            sent: Compute::new(device, &sent::PROGRAM, &sent::COMPUTE_MAIN)?,
            resettled: Compute::new(device, &resettled::PROGRAM, &resettled::COMPUTE_MAIN)?,
        })
    }

    pub fn berthed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        berths: &'a Berths,
        sent: &Sent,
    ) -> Option<Berthed> {
        let table = &berths.table;
        let bytes = bytes_of(sent.shown.room);

        let (had, is_written) = match sent.table {
            Table::Empty => return None,
            Table::Stays if sent.count == 0 => (graph.records_left_in(table, bytes)?, true),
            Table::Stays => (graph.records_staying_in(table, bytes)?, true),
            Table::Afresh => (graph.records(bytes), false),

            Table::Resettled { from, slots } => {
                let had = graph.records_left_in(table, bytes_of(from))?;

                (self.resettled(graph, had, (slots, bytes)), true)
            }
        };

        let berthed = if sent.count == 0 {
            Berthed {
                berths: had,
                stood_before: None,
            }
        } else {
            self.sent(graph, sent, had, is_written)
        };

        if matches!(sent.table, Table::Afresh | Table::Resettled { .. }) {
            graph.keep_records(berthed.berths, table);
        }

        Some(berthed)
    }

    fn resettled<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        had: Records,
        (slots, bytes): (u32, u64),
    ) -> Records {
        let blank = graph.records(bytes);
        let over = over_groups(slots.div_ceil(SLOTS_OF_A_GROUP).max(1));
        let mut pass = graph.compute(&self.resettled, over, &Resettling { slots }.bytes());

        pass.reads_records(resettled::bound::HAD, had);
        pass.writes_records(resettled::bound::BERTHS, blank)
    }

    fn sent<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        sent: &Sent,
        berths: Records,
        is_written: bool,
    ) -> Berthed {
        let sending = Sending {
            changes: sent.count,
        };
        let blank =
            graph.records(u64::from(sent.count.next_power_of_two()) * size_of::<Stand>() as u64);
        let over = over_groups(sent.count.div_ceil(SLOTS_OF_A_GROUP));

        let mut pass = graph.compute(&self.sent, over, &sending.bytes());

        pass.is_given(sent::bound::CHANGES, &sent.changes);

        Berthed {
            berths: if is_written {
                pass.writes_upon_records(sent::bound::BERTHS, berths)
            } else {
                pass.writes_records(sent::bound::BERTHS, berths)
            },
            stood_before: Some(pass.writes_records(sent::bound::STOOD_BEFORE, blank)),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::{glow_otherwise, room_for, within};
    use crate::lights::Glows;

    #[test]
    fn a_place_is_the_cell_it_is_in_and_how_far_into_it() {
        let place = DVec3::new(1.0e6 + 0.25, -0.25, 0.0);

        assert_eq!(within(place), ([1_000_000, -1, 0], [0.25, 0.75, 0.0]));
    }

    #[test]
    fn there_is_room_for_as_many_as_stand_and_for_none_where_none_do() {
        assert_eq!([0, 1, 64, 65].map(room_for), [0, 64, 64, 128]);
    }

    #[test]
    fn only_what_glows_otherwise_than_before_is_sent_again() {
        let glowing = |first_light| Glows {
            first_light,
            ..Glows::NOT
        };
        let before = [(1, glowing(0)), (4, glowing(2)), (9, glowing(5))];
        let now = [(1, glowing(0)), (4, glowing(3)), (7, glowing(5))];
        let otherwise = |now, before| {
            let mut slots: Vec<u32> = glow_otherwise(now, before).collect();

            slots.sort_unstable();
            slots.dedup();

            slots
        };

        assert_eq!(otherwise(&now, &before), [4, 7, 9]);
        assert_eq!(otherwise(&now, &now), []);
    }
}
