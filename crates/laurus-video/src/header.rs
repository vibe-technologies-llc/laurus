use std::sync::Arc;

use laurus_core::av1::{
    Chosen, Deblocked, Directed, FEATURES_OF_A_SEGMENT, Grain, Held, Kind, MOST_TILES_A_SIDE,
    Mingled, Moved, NAMES, Picture, Points, Quantized, REFERENCES, REFERS_TO_NONE, Restored,
    Restoring, SEGMENTS, SLOTS, Segmented, Sequence, Subsampled, Tiles, Transforms, Varied, Warp,
};

use crate::{
    bits::{Bits, EndsEarly, Layer},
    pictures::Unfit,
    sequence::{Said, Timed},
};

const EVERY_SLOT: u8 = 0xff;
const INTERPOLATED_AS_EACH_BLOCK_SAYS: u8 = 4;
const BITS_OF_A_RENDERED_SIDE: u32 = 16;
const MOST_ACROSS_A_TILE: u32 = 4096;
const MOST_PIXELS_OF_A_TILE: u32 = 4096 * 2304;
const LOG_OF_A_SMALL_BLOCK: u32 = 6;
const BITS_OF_A_FEATURE: [u32; FEATURES_OF_A_SEGMENT] = [8, 6, 6, 6, 6, 3, 0, 0];
const MOST_OF_A_FEATURE: [i32; FEATURES_OF_A_SEGMENT] = [255, 63, 63, 63, 63, 7, 0, 0];
const FEATURES_WITH_A_SIGN: usize = 5;
const QUANTIZER_OF_A_SEGMENT: usize = 0;
const BITS_OF_A_DELTA: u32 = 7;
const ONE_IN_A_WARP: i32 = 1 << 16;
const BITS_A_WARP_IS_KEPT_IN: u32 = 16;
const SMALLEST_BITS_OF_A_WARP: u32 = 3;
const MOST_TURNS_OF_A_WARP: u32 = 32;
const MOST_LAG: usize = 3;
const FIRST_REFERENCE: u8 = 1;
const GOLDEN: usize = 3;
const BACKWARD: usize = 4;
const SECOND_ALTERNATE: usize = 5;
const ALTERNATE: usize = 6;

type Read<T> = std::result::Result<T, Unfit>;

pub enum Header {
    ShowsAgain(usize),
    Decodes(Arc<Picture>),
}

struct Reader<'a, 'b> {
    bits: &'b mut Bits<'a>,
    sequence: &'b Sequence,
    held: &'b Held,
}

fn log_reaching(from: u32, wanted: u32) -> u32 {
    (0..u32::BITS)
        .find(|log| u64::from(from) << log >= u64::from(wanted))
        .unwrap_or(0)
}

pub fn logs_of(tiles: &Tiles) -> [u32; 2] {
    [&tiles.across, &tiles.down].map(|side| log_reaching(1, side.len() as u32))
}

fn uniform(blocks: u32, log: u32) -> Vec<u16> {
    let each = ((blocks + (1 << log) - 1) >> log).max(1);

    (0..blocks)
        .step_by(each as usize)
        .map(|from| (blocks - from).min(each) as u16)
        .collect()
}

pub fn after(sequence: &Sequence, order: u8, other: u8) -> i32 {
    if sequence.bits_of_an_order == 0 {
        return 0;
    }

    let middle = 1 << (sequence.bits_of_an_order - 1);
    let apart = i32::from(order) - i32::from(other);

    (apart & (middle - 1)) - (apart & middle)
}

pub fn read(
    bits: &mut Bits<'_>,
    Said { sequence, timed }: &Said,
    held: &Held,
    layer: Option<Layer>,
) -> Read<Header> {
    Reader {
        bits,
        sequence,
        held,
    }
    .header(timed, layer)
}

impl Reader<'_, '_> {
    fn flag_if(&mut self, is_said: bool) -> std::result::Result<bool, EndsEarly> {
        if is_said { self.bits.flag() } else { Ok(false) }
    }

    fn chosen(&mut self, chosen: Chosen) -> Read<bool> {
        Ok(match chosen {
            Chosen::Never => false,
            Chosen::Always => true,
            Chosen::ByThePicture => self.bits.flag()?,
        })
    }

    fn held(&self, slot: u8) -> Read<&Arc<Picture>> {
        self.held
            .get(usize::from(slot))
            .and_then(Option::as_ref)
            .ok_or(Unfit::RefersToNothing { slot })
    }

    fn primary(&self, picture: &Picture) -> Read<Option<&Arc<Picture>>> {
        if picture.primary == REFERS_TO_NONE {
            return Ok(None);
        }

        self.held(picture.refers_to[usize::from(picture.primary)])
            .map(Some)
    }

    fn says_when_it_shows(&mut self, timed: &Timed) -> Read<()> {
        if let Some(model) = timed.model.filter(|_| !timed.shows_evenly) {
            self.bits.read(model.bits_of_a_showing)?;
        }

        Ok(())
    }

    fn header(mut self, timed: &Timed, layer: Option<Layer>) -> Read<Header> {
        let sequence = *self.sequence;
        let is_reduced = sequence.is_reduced;

        if !is_reduced && self.bits.flag()? {
            let slot = self.bits.small(3)?;

            self.says_when_it_shows(timed)?;

            let shown = Arc::clone(self.held(slot)?);

            if let Some(numbered) = sequence.numbered
                && self.bits.read(numbered.bits_of_a_number)? != shown.number
            {
                return Err(Unfit::RefersToNothing { slot });
            }

            if !shown.can_be_shown_later {
                return Err(Unfit::ShowsWhatIsNotShown { slot });
            }

            return Ok(Header::ShowsAgain(usize::from(slot)));
        }

        let mut picture = Picture {
            is_shown: true,
            resists_errors: true,
            primary: REFERS_TO_NONE,
            ..Picture::default()
        };

        if !is_reduced {
            picture.kind = match self.bits.read(2)? {
                0 => Kind::Key,
                1 => Kind::Inter,
                2 => Kind::IntraOnly,
                _ => Kind::Switch,
            };
            picture.is_shown = self.bits.flag()?;

            if picture.is_shown {
                self.says_when_it_shows(timed)?;
                picture.can_be_shown_later = picture.kind != Kind::Key;
            } else {
                picture.can_be_shown_later = self.bits.flag()?;
            }

            picture.resists_errors = picture.kind == Kind::Switch
                || picture.kind == Kind::Key && picture.is_shown
                || self.bits.flag()?;
        }

        let is_a_start = picture.kind == Kind::Key && picture.is_shown;
        let is_intra = picture.kind.is_intra();

        picture.updates_contexts_as_read = !self.bits.flag()?;
        picture.screen_content = self.chosen(sequence.tools.screen_content)?;
        picture.integer_motion =
            picture.screen_content && self.chosen(sequence.tools.integer_motion)? || is_intra;

        if let Some(numbered) = sequence.numbered {
            picture.number = self.bits.read(numbered.bits_of_a_number)?;
        }

        picture.sized_otherwise =
            picture.kind == Kind::Switch || !is_reduced && self.bits.flag()?;
        picture.order = self.bits.small(sequence.bits_of_an_order)?;

        if !is_intra && !picture.resists_errors {
            picture.primary = self.bits.small(3)?;
        }

        self.tells_when_it_leaves(&mut picture, timed, layer)?;

        picture.refreshes = if is_a_start || picture.kind == Kind::Switch {
            EVERY_SLOT
        } else {
            self.bits.small(SLOTS as u32)?
        };

        if picture.kind == Kind::IntraOnly && picture.refreshes == EVERY_SLOT {
            return Err(Unfit::KeepsWhatItMayNot);
        }

        if picture.resists_errors
            && sequence.tools.order_hint
            && (!is_intra || picture.refreshes != EVERY_SLOT)
        {
            for slot in 0..SLOTS as u8 {
                let order = self.bits.small(sequence.bits_of_an_order)?;

                if self.held(slot)?.order != order {
                    return Err(Unfit::RefersToNothing { slot });
                }
            }
        }

        if is_intra {
            self.sized(&mut picture)?;
            picture.copies_within =
                self.flag_if(picture.screen_content && picture.size[0] == picture.width_coded())?;
        } else {
            self.refers(&mut picture)?;
        }

        picture.updates_contexts_at_its_end =
            !is_reduced && picture.updates_contexts_as_read && !self.bits.flag()?;
        picture.tiles = self.tiles(&picture)?;
        picture.quantized = self.quantized()?;
        picture.segmented = self.segmented(&picture)?;
        picture.varied = self.varied(&picture)?;

        let is_lossless = is_lossless(&picture);
        let is_filtered = !is_lossless && !picture.copies_within;

        picture.deblocked = self.deblocked(&picture, is_filtered)?;
        picture.directed = self.directed(is_filtered)?;
        picture.restored = self.restored(
            (!is_lossless || picture.width_coded() != picture.size[0]) && !picture.copies_within,
        )?;
        picture.transforms = if is_lossless {
            Transforms::Smallest
        } else if self.bits.flag()? {
            Transforms::Chosen
        } else {
            Transforms::Largest
        };
        picture.compounds = self.flag_if(!is_intra)?;
        picture.skips = self.skips(&picture)?;
        picture.warps =
            self.flag_if(!is_intra && !picture.resists_errors && sequence.tools.warped_motion)?;
        picture.fewer_transforms = self.bits.flag()?;

        if !is_intra {
            picture.moved = self.moved(&picture)?;
        }

        picture.grain = self.grain(&picture)?;

        Ok(Header::Decodes(Arc::new(picture)))
    }

    fn tells_when_it_leaves(
        &mut self,
        picture: &mut Picture,
        timed: &Timed,
        layer: Option<Layer>,
    ) -> Read<()> {
        let Some(model) = timed.model else {
            return Ok(());
        };

        picture.tells_when_it_leaves = self.bits.flag()?;

        if !picture.tells_when_it_leaves {
            return Ok(());
        }

        let layer = layer.unwrap_or(Layer {
            temporal: 0,
            spatial: 0,
        });
        let is_served = |serves: u32| {
            serves == 0
                || serves >> layer.temporal & 1 == 1 && serves >> (layer.spatial + 8) & 1 == 1
        };

        for point in &timed.points {
            if point.has_a_decoder_model && is_served(point.serves) {
                self.bits.read(model.bits_of_a_removal)?;
            }
        }

        Ok(())
    }

    fn narrowed(&mut self) -> Read<Option<u8>> {
        if !self.flag_if(self.sequence.tools.superres)? {
            return Ok(None);
        }

        Ok(Some(self.bits.small(3)?))
    }

    fn sized(&mut self, picture: &mut Picture) -> Read<()> {
        picture.size = if picture.sized_otherwise {
            let [across, down] = self.sequence.bits_of_a_side;

            [self.bits.read(across)? + 1, self.bits.read(down)? + 1]
        } else {
            self.sequence.most
        };
        picture.narrowed = self.narrowed()?;
        picture.rendered_otherwise = self.bits.flag()?;

        if picture.rendered_otherwise {
            self.bits.read(BITS_OF_A_RENDERED_SIDE)?;
            self.bits.read(BITS_OF_A_RENDERED_SIDE)?;
        }

        self.fits(picture)
    }

    fn fits(&self, picture: &Picture) -> Read<()> {
        let [width, height] = picture.size;
        let most = self.sequence.most;

        if width > most[0] || height > most[1] {
            return Err(Unfit::LargerThanSaid { width, height });
        }

        Ok(())
    }

    fn sized_as_a_reference(&mut self, picture: &mut Picture) -> Read<()> {
        for slot in picture.refers_to {
            if self.bits.flag()? {
                picture.size = self.held(slot)?.size;
                picture.narrowed = self.narrowed()?;

                return self.fits(picture);
            }
        }

        self.sized(picture)
    }

    fn refers(&mut self, picture: &mut Picture) -> Read<()> {
        let sequence = *self.sequence;

        picture.refers_shortly = self.flag_if(sequence.tools.order_hint)?;

        if picture.refers_shortly {
            let last = self.bits.small(3)?;
            let golden = self.bits.small(3)?;

            picture.refers_to = self.referred_shortly(picture.order, last, golden)?;
        }

        for index in 0..REFERENCES {
            if !picture.refers_shortly {
                picture.refers_to[index] = self.bits.small(3)?;
            }

            if let Some(numbered) = sequence.numbered {
                let behind = self.bits.read(numbered.bits_of_a_difference)? + 1;
                let slot = picture.refers_to[index];

                let within = (1 << numbered.bits_of_a_number) - 1;
                let expected = picture.number.wrapping_sub(behind) & within;

                picture.expected[index] = expected;

                if self.held(slot)?.number != expected {
                    return Err(Unfit::RefersToNothing { slot });
                }
            }
        }

        if picture.sized_otherwise && !picture.resists_errors {
            self.sized_as_a_reference(picture)?;
        } else {
            self.sized(picture)?;
        }

        for (index, slot) in picture.refers_to.into_iter().enumerate() {
            let held = self.held(slot)?;

            if !scales_to(held.size, [picture.width_coded(), picture.size[1]]) {
                return Err(Unfit::RefersToAnotherSize { slot });
            }

            picture.orders[index + 1] = held.order;

            if after(&sequence, held.order, picture.order) > 0 {
                picture.lies_ahead |= 1 << (index + 1);
            }
        }

        picture.precise_motion = self.flag_if(!picture.integer_motion)?;
        picture.interpolated = if self.bits.flag()? {
            INTERPOLATED_AS_EACH_BLOCK_SAYS
        } else {
            self.bits.small(2)?
        };
        picture.motion_modes_switch = self.bits.flag()?;
        picture.motion_from_references =
            self.flag_if(!picture.resists_errors && sequence.tools.ref_frame_mvs)?;

        Ok(())
    }

    fn referred_shortly(&self, order: u8, last: u8, golden: u8) -> Read<[u8; REFERENCES]> {
        let mut apart = [0; SLOTS];

        for (slot, apart) in (0..).zip(&mut apart) {
            *apart = after(self.sequence, self.held(slot)?.order, order);
        }

        let mut named = [None; REFERENCES];
        let mut is_used = [false; SLOTS];
        let latest = |among: &dyn Fn(usize) -> bool| {
            (0..SLOTS)
                .filter(|slot| among(*slot))
                .max_by_key(|slot| (apart[*slot], *slot))
        };
        let earliest = |among: &dyn Fn(usize) -> bool| {
            (0..SLOTS)
                .filter(|slot| among(*slot))
                .min_by_key(|slot| (apart[*slot], *slot))
        };

        named[0] = Some(last);
        named[GOLDEN] = Some(golden);
        is_used[usize::from(last)] = true;
        is_used[usize::from(golden)] = true;

        for (name, takes_the_latest) in [
            (ALTERNATE, true),
            (BACKWARD, false),
            (SECOND_ALTERNATE, false),
        ] {
            let is_free_and_ahead = |slot: usize| !is_used[slot] && apart[slot] >= 0;
            let found = if takes_the_latest {
                latest(&is_free_and_ahead)
            } else {
                earliest(&is_free_and_ahead)
            };

            if let Some(slot) = found {
                named[name] = Some(slot as u8);
                is_used[slot] = true;
            }
        }

        for name in &mut named[1..] {
            if name.is_some() {
                continue;
            }

            if let Some(slot) = latest(&|slot| !is_used[slot] && apart[slot] < 0) {
                *name = Some(slot as u8);
                is_used[slot] = true;
            }
        }

        let fallen_back_on = earliest(&|_| true).unwrap_or(0) as u8;

        Ok(named.map(|slot| slot.unwrap_or(fallen_back_on)))
    }

    fn cut(&mut self, blocks: u32, widest: u32) -> Read<Vec<u16>> {
        let mut cut = Vec::new();
        let mut from = 0;

        while from < blocks {
            if cut.len() == MOST_TILES_A_SIDE {
                return Err(Unfit::InTooManyTiles);
            }

            let wide = self.bits.below((blocks - from).min(widest))? + 1;

            cut.push(wide as u16);
            from += wide;
        }

        Ok(cut)
    }

    fn cut_evenly(&mut self, blocks: u32, least: u32) -> Read<Vec<u16>> {
        let most = log_reaching(1, blocks.min(MOST_TILES_A_SIDE as u32));

        let mut log = least;

        while log < most && self.bits.flag()? {
            log += 1;
        }

        Ok(uniform(blocks, log))
    }

    fn tiles(&mut self, picture: &Picture) -> Read<Tiles> {
        let tools = &self.sequence.tools;
        let [across, down] = picture.blocks(tools);
        let log_of_a_block = LOG_OF_A_SMALL_BLOCK + u32::from(tools.large_blocks);

        let widest = MOST_ACROSS_A_TILE >> log_of_a_block;
        let largest = MOST_PIXELS_OF_A_TILE >> (2 * log_of_a_block);
        let least_across = log_reaching(widest, across);

        let least = least_across.max(log_reaching(largest, across * down));

        let mut tiles = Tiles::default();

        if self.bits.flag()? {
            tiles.across = self.cut_evenly(across, least_across)?;

            let [log, _] = logs_of(&tiles);

            tiles.down = self.cut_evenly(down, least.saturating_sub(log))?;
        } else {
            tiles.across = self.cut(across, widest)?;

            let widest = tiles.across.iter().copied().max().unwrap_or(1);
            let largest = if least > 0 {
                (across * down) >> (least + 1)
            } else {
                across * down
            };

            tiles.down = self.cut(down, (largest / u32::from(widest)).max(1))?;
        }

        if tiles.across.len() > MOST_TILES_A_SIDE || tiles.down.len() > MOST_TILES_A_SIDE {
            return Err(Unfit::InTooManyTiles);
        }

        let logs = logs_of(&tiles);

        if logs != [0; 2] {
            tiles.context_from = self.bits.read(logs[0] + logs[1])? as u16;
            tiles.bytes_of_a_size = self.bits.small(2)? + 1;
        }

        if usize::from(tiles.context_from) >= tiles.count() {
            return Err(Unfit::InTooManyTiles);
        }

        Ok(tiles)
    }

    fn delta(&mut self) -> Read<i8> {
        if self.bits.flag()? {
            Ok(self.bits.signed(BITS_OF_A_DELTA)? as i8)
        } else {
            Ok(0)
        }
    }

    fn quantized(&mut self) -> Read<Quantized> {
        let has_chroma = self.sequence.subsampled != Subsampled::Monochrome;
        let is_apart = self.sequence.tools.separate_uv_delta_q;

        let mut quantized = Quantized {
            base: self.bits.small(8)?,
            luma_dc: self.delta()?,
            ..Quantized::default()
        };

        if has_chroma {
            quantized.red_differs = self.flag_if(is_apart)?;
            quantized.blue = [self.delta()?, self.delta()?];
            quantized.red = if quantized.red_differs {
                [self.delta()?, self.delta()?]
            } else {
                quantized.blue
            };
        }

        if self.bits.flag()? {
            let luma = self.bits.small(4)?;
            let blue = self.bits.small(4)?;
            let red = if is_apart { self.bits.small(4)? } else { blue };

            quantized.matrices = Some([luma, blue, red]);
        }

        Ok(quantized)
    }

    fn segmented(&mut self, picture: &Picture) -> Read<Segmented> {
        if !self.bits.flag()? {
            return Ok(Segmented::default());
        }

        let primary = self.primary(picture)?.map(|held| held.segmented);

        let mut segmented = Segmented {
            is_enabled: true,
            updates_the_map: true,
            updates_the_data: true,
            ..Segmented::default()
        };

        if let Some(was) = primary {
            segmented.updates_the_map = self.bits.flag()?;
            segmented.updates_by_time = self.flag_if(segmented.updates_the_map)?;
            segmented.updates_the_data = self.bits.flag()?;
            segmented.enabled = was.enabled;
            segmented.data = was.data;
        }

        if !segmented.updates_the_data {
            return Ok(segmented);
        }

        segmented.enabled = [0; SEGMENTS];
        segmented.data = [[0; FEATURES_OF_A_SEGMENT]; SEGMENTS];

        for segment in 0..SEGMENTS {
            for feature in 0..FEATURES_OF_A_SEGMENT {
                if !self.bits.flag()? {
                    continue;
                }

                let most = MOST_OF_A_FEATURE[feature];
                let value = if feature < FEATURES_WITH_A_SIGN {
                    self.bits.signed(BITS_OF_A_FEATURE[feature] + 1)?
                } else {
                    self.bits.read(BITS_OF_A_FEATURE[feature])?.cast_signed()
                };

                segmented.enabled[segment] |= 1 << feature;
                segmented.data[segment][feature] = value.clamp(-most, most) as i16;
            }
        }

        Ok(segmented)
    }

    fn varied(&mut self, picture: &Picture) -> Read<Varied> {
        let mut varied = Varied::default();

        if self.flag_if(picture.quantized.base > 0)? {
            varied.by_quantizer = Some(self.bits.small(2)?);

            if self.flag_if(!picture.copies_within)? {
                varied.by_filter = Some(self.bits.small(2)?);
                varied.each_filter = self.bits.flag()?;
            }
        }

        Ok(varied)
    }

    fn deblocked(&mut self, picture: &Picture, is_filtered: bool) -> Read<Deblocked> {
        if !is_filtered {
            return Ok(Deblocked::default());
        }

        let was = self
            .primary(picture)?
            .map_or_else(Deblocked::default, |held| held.deblocked);

        let mut deblocked = Deblocked {
            by_reference: was.by_reference,
            by_mode: was.by_mode,
            ..Deblocked::default()
        };

        deblocked.levels[0] = self.bits.small(6)?;
        deblocked.levels[1] = self.bits.small(6)?;

        if self.sequence.subsampled != Subsampled::Monochrome && deblocked.levels[..2] != [0; 2] {
            deblocked.levels[2] = self.bits.small(6)?;
            deblocked.levels[3] = self.bits.small(6)?;
        }

        deblocked.sharpness = self.bits.small(3)?;
        deblocked.varies = self.bits.flag()?;
        deblocked.updates = self.flag_if(deblocked.varies)?;

        if deblocked.updates {
            for index in 0..deblocked.by_reference.len() {
                if self.bits.flag()? {
                    deblocked.updated_references |= 1 << index;
                    deblocked.by_reference[index] = self.bits.signed(BITS_OF_A_DELTA)? as i8;
                }
            }

            for index in 0..deblocked.by_mode.len() {
                if self.bits.flag()? {
                    deblocked.updated_modes |= 1 << index;
                    deblocked.by_mode[index] = self.bits.signed(BITS_OF_A_DELTA)? as i8;
                }
            }
        }

        Ok(deblocked)
    }

    fn directed(&mut self, is_filtered: bool) -> Read<Directed> {
        if !is_filtered || !self.sequence.tools.cdef {
            return Ok(Directed::default());
        }

        let has_chroma = self.sequence.subsampled != Subsampled::Monochrome;

        let mut directed = Directed {
            damping_over_three: self.bits.small(2)?,
            bits: self.bits.small(2)?,
            ..Directed::default()
        };

        for index in 0..1 << directed.bits {
            directed.luma[index] = [self.bits.small(4)?, self.bits.small(2)?];

            if has_chroma {
                directed.chroma[index] = [self.bits.small(4)?, self.bits.small(2)?];
            }
        }

        Ok(directed)
    }

    fn restored(&mut self, may_be: bool) -> Read<Restored> {
        let tools = self.sequence.tools;
        let planes = if self.sequence.subsampled == Subsampled::Monochrome {
            1
        } else {
            3
        };

        let mut restored = Restored::default();

        if !may_be || !tools.restoration {
            return Ok(restored);
        }

        for with in &mut restored.with[..planes] {
            *with = match self.bits.read(2)? {
                0 => Restoring::Nothing,
                1 => Restoring::Switchable,
                2 => Restoring::Wiener,
                _ => Restoring::SelfGuided,
            };
        }

        if !restored.is_used() {
            return Ok(restored);
        }

        let mut doubled = 1 + u8::from(self.bits.flag()?);

        if tools.large_blocks {
            doubled += 1;
        } else if doubled == 2 {
            doubled += u8::from(self.bits.flag()?);
        }

        let has_restored_chroma = restored.with[1..]
            .iter()
            .any(|with| *with != Restoring::Nothing);
        let halved =
            self.flag_if(self.sequence.subsampled == Subsampled::Both && has_restored_chroma)?;
        let of_chroma = doubled - u8::from(halved);

        restored.sizes_doubled_over_32 = [doubled, of_chroma, of_chroma];

        Ok(restored)
    }

    fn skips(&mut self, picture: &Picture) -> Read<Option<[u8; 2]>> {
        if !picture.compounds || !self.sequence.tools.order_hint {
            return Ok(None);
        }

        let orders = || (FIRST_REFERENCE..).zip(&picture.orders[1..]);
        let apart = |order: u8, from: u8| after(self.sequence, order, from);

        let nearest_before = |from: u8| {
            orders()
                .filter(|(_, order)| apart(**order, from) < 0)
                .reduce(|nearest, one| {
                    if apart(*one.1, *nearest.1) > 0 {
                        one
                    } else {
                        nearest
                    }
                })
        };

        let ahead = orders()
            .filter(|(_, order)| apart(**order, picture.order) > 0)
            .reduce(|nearest, one| {
                if apart(*one.1, *nearest.1) < 0 {
                    one
                } else {
                    nearest
                }
            });
        let Some((before, order)) = nearest_before(picture.order) else {
            return Ok(None);
        };

        let Some((other, _)) = ahead.or_else(|| nearest_before(*order)) else {
            return Ok(None);
        };

        Ok(self
            .bits
            .flag()?
            .then_some([before.min(other), before.max(other)]))
    }

    fn moved(&mut self, picture: &Picture) -> Read<[Moved; NAMES]> {
        let was = self
            .primary(picture)?
            .map_or_else(|| [Moved::default(); NAMES], |held| held.moved);

        let mut moved = [Moved::default(); NAMES];

        for (moved, was) in moved.iter_mut().zip(was).skip(1) {
            *moved = self.warped(was, picture.precise_motion)?;
        }

        Ok(moved)
    }

    fn warped(&mut self, was: Moved, is_precise: bool) -> Read<Moved> {
        let warp = if !self.bits.flag()? {
            return Ok(Moved::default());
        } else if self.bits.flag()? {
            Warp::Turned
        } else if self.bits.flag()? {
            Warp::Moved
        } else {
            Warp::Sheared
        };

        let mut by = Moved::default().by;
        let (most_bits, kept_bits) = if warp == Warp::Moved {
            (8 + u32::from(is_precise), 2 + u32::from(is_precise))
        } else {
            (12, 6)
        };

        if warp >= Warp::Turned {
            by[2] = self.part_of_a_warp(was.by[2], ONE_IN_A_WARP, 12, 15)?;
            by[3] = self.part_of_a_warp(was.by[3], 0, 12, 15)?;

            if warp == Warp::Sheared {
                by[4] = self.part_of_a_warp(was.by[4], 0, 12, 15)?;
                by[5] = self.part_of_a_warp(was.by[5], ONE_IN_A_WARP, 12, 15)?;
            } else {
                by[4] = -by[3];
                by[5] = by[2];
            }
        }

        by[0] = self.part_of_a_warp(was.by[0], 0, most_bits, kept_bits)?;
        by[1] = self.part_of_a_warp(was.by[1], 0, most_bits, kept_bits)?;

        Ok(Moved { warp, by })
    }

    fn part_of_a_warp(&mut self, was: i32, about: i32, most: u32, kept: u32) -> Read<i32> {
        let dropped = BITS_A_WARP_IS_KEPT_IN - kept;
        let most = 1u32 << most;
        let span = 2 * most + 1;

        let around = ((was >> dropped) - (about >> dropped))
            .saturating_add_unsigned(most)
            .clamp(0, (span - 1).cast_signed())
            .cast_unsigned();
        let value = self.in_growing_steps(span)?;

        let found = if around << 1 <= span {
            recentred(around, value)
        } else {
            span - 1 - recentred(span - 1 - around, value)
        };

        Ok(((found.cast_signed() - most.cast_signed()) << dropped) + about)
    }

    fn in_growing_steps(&mut self, span: u32) -> Read<u32> {
        let mut passed = 0;

        for turn in 0..MOST_TURNS_OF_A_WARP {
            let bits = if turn == 0 {
                SMALLEST_BITS_OF_A_WARP
            } else {
                SMALLEST_BITS_OF_A_WARP + turn - 1
            };
            let step = 1 << bits;

            if span <= passed + 3 * step {
                return Ok((self.bits.below(span - passed)? + passed).min(span - 1));
            }

            if !self.bits.flag()? {
                return Ok(self.bits.read(bits)? + passed);
            }

            passed += step;
        }

        Err(Unfit::EndsEarly)
    }

    fn points<const MOST: usize>(&mut self) -> Read<Points<MOST>> {
        let mut points = Points {
            count: self.bits.small(4)?,
            at: [0; MOST],
            scaled: [0; MOST],
        };

        let count = usize::from(points.count);

        if count > MOST {
            return Err(Unfit::GrainOutOfBounds);
        }

        for index in 0..count {
            points.at[index] = self.bits.small(8)?;
            points.scaled[index] = self.bits.small(8)?;
        }

        if !points.at[..count].is_sorted_by(|one, next| one < next) {
            return Err(Unfit::GrainOutOfBounds);
        }

        Ok(points)
    }

    fn mingled(&mut self, is_said: bool) -> Read<Mingled> {
        if !is_said {
            return Ok(Mingled::default());
        }

        Ok(Mingled {
            by: self.bits.small(8)?,
            by_luma: self.bits.small(8)?,
            offset: self.bits.read(9)? as u16,
        })
    }

    fn grain(&mut self, picture: &Picture) -> Read<Option<Grain>> {
        let may_be_shown = picture.is_shown || picture.can_be_shown_later;

        if !self.flag_if(self.sequence.tools.film_grain && may_be_shown)? {
            return Ok(None);
        }

        let seed = self.bits.read(16)? as u16;

        if picture.kind == Kind::Inter && !self.bits.flag()? {
            let slot = self.bits.small(3)?;

            if !picture.refers_to.contains(&slot) {
                return Err(Unfit::GrainOutOfBounds);
            }

            let was = self.held(slot)?.grain.ok_or(Unfit::GrainOutOfBounds)?;

            return Ok(Some(Grain {
                seed,
                is_said_anew: false,
                ..was
            }));
        }

        let mut grain = Grain {
            seed,
            is_said_anew: true,
            luma: self.points()?,
            ..Grain::default()
        };
        let is_monochrome = self.sequence.subsampled == Subsampled::Monochrome;
        let is_halved = self.sequence.subsampled == Subsampled::Both;
        let has_luma = grain.luma.count > 0;

        grain.chroma_follows_luma = self.flag_if(!is_monochrome)?;

        if !is_monochrome && !grain.chroma_follows_luma && (has_luma || !is_halved) {
            grain.blue = self.points()?;
            grain.red = self.points()?;
        }

        if is_halved && (grain.blue.count > 0) != (grain.red.count > 0) {
            return Err(Unfit::GrainOutOfBounds);
        }

        grain.scaling_over_eight = self.bits.small(2)?;
        grain.lag = self.bits.small(2)?;

        let lag = usize::from(grain.lag).min(MOST_LAG);
        let of_luma = 2 * lag * (lag + 1);
        let of_chroma = of_luma + usize::from(has_luma);

        if has_luma {
            for weight in &mut grain.weights_of_luma[..of_luma] {
                *weight = self.bits.small(8)?;
            }
        }

        if grain.chroma_follows_luma || grain.blue.count > 0 {
            for weight in &mut grain.weights_of_blue[..of_chroma] {
                *weight = self.bits.small(8)?;
            }
        }

        if grain.chroma_follows_luma || grain.red.count > 0 {
            for weight in &mut grain.weights_of_red[..of_chroma] {
                *weight = self.bits.small(8)?;
            }
        }

        grain.weight_shift_over_six = self.bits.small(2)?;
        grain.scale_shift = self.bits.small(2)?;
        grain.blue_mingled = self.mingled(grain.blue.count > 0)?;
        grain.red_mingled = self.mingled(grain.red.count > 0)?;
        grain.overlaps = self.bits.flag()?;
        grain.stays_in_limited_range = self.bits.flag()?;

        Ok(Some(grain))
    }
}

fn recentred(around: u32, value: u32) -> u32 {
    if value > 2 * around {
        value
    } else if value & 1 == 1 {
        around - value.div_ceil(2)
    } else {
        around + (value >> 1)
    }
}

fn scales_to(from: [u32; 2], to: [u32; 2]) -> bool {
    from.into_iter()
        .zip(to)
        .all(|(from, to)| 2 * to >= from && to <= 16 * from)
}

fn is_lossless(picture: &Picture) -> bool {
    let Quantized {
        base,
        luma_dc,
        blue,
        red,
        ..
    } = picture.quantized;
    let Segmented { enabled, data, .. } = picture.segmented;

    let is_plain = luma_dc == 0 && blue == [0; 2] && red == [0; 2];

    is_plain
        && enabled.iter().zip(data).all(|(enabled, data)| {
            let by = if enabled >> QUANTIZER_OF_A_SEGMENT & 1 == 1 {
                i32::from(data[QUANTIZER_OF_A_SEGMENT])
            } else {
                0
            };

            i32::from(base) + by <= 0
        })
}
