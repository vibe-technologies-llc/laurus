use std::io::Read;

use laurus_core::Coding;

use super::{MOST_ACROSS_FROM_AFAR, Panorama, SunWithin, whole_sky};
use crate::{
    error::{Error, Result},
    packed::{Reader, Writer},
    stored::Kind,
    texture::{self, Levels, Since, Texture, Unread},
};

const WHOLE: Since = Since::Level(0);
const BYTES_OF_A_DIGEST: usize = 32;
const BYTES_THAT_SAY_HOW: usize = 4;
const BYTES_THAT_SAY_HOW_LONG: usize = 4;
const MOST_BYTES_BEFORE_THE_LEVELS: usize = 1 << 18;

#[derive(Clone, Debug, PartialEq)]
pub struct SkyLevels {
    pub sun: Option<SunWithin>,
    pub from_afar: Texture,
    pub levels: Levels,
}

impl Panorama {
    #[must_use]
    pub fn since(self, since: Since) -> SkyLevels {
        SkyLevels {
            sun: self.sun,
            from_afar: self.from_afar,
            levels: self.texture.since(since),
        }
    }
}

fn unreadable() -> Error {
    Error::Unreadable {
        kind: Kind::Panorama,
    }
}

fn is_seen_from_afar(from_afar: &Texture, (width, height): (u32, u32)) -> bool {
    let sides = (from_afar.width, from_afar.height);
    let coarsest = Coding::most_levels(width, height);

    from_afar.coding == Coding::SharedExponent
        && from_afar.laid.is_none()
        && from_afar.width <= MOST_ACROSS_FROM_AFAR
        && (0..coarsest).any(|level| Coding::level_of(width, height, level) == sides)
}

fn is_a_sky(levels: &Levels) -> bool {
    matches!(levels.coding, Coding::LightBlocks | Coding::SharedExponent)
        && levels.laid.is_none()
        && whole_sky(levels.width, levels.height).is_ok()
}

pub fn packed(sky: &Panorama) -> Vec<u8> {
    let mut before_the_levels = Writer::default();

    before_the_levels.maybe(sky.sun.as_ref(), |writer, sun| sun.pack(writer));
    before_the_levels.bytes(&sky.from_afar.packed());

    let before_the_levels = before_the_levels.done();

    let before_the_levels = [
        &(before_the_levels.len() as u32).to_le_bytes()[..],
        &before_the_levels,
        blake3::hash(&before_the_levels).as_bytes(),
    ]
    .concat();

    texture::packed_after(before_the_levels, &sky.texture)
}

pub fn read(
    from: &mut (impl Read + ?Sized),
    bytes: u64,
    since: Since,
) -> std::result::Result<SkyLevels, Unread> {
    let mut length = [0; BYTES_THAT_SAY_HOW_LONG];

    from.read_exact(&mut length)?;

    let length = u32::from_le_bytes(length) as usize;

    if length > MOST_BYTES_BEFORE_THE_LEVELS {
        return Err(Unread::Unreadable);
    }

    let mut before_the_levels = vec![0; length];
    let mut digest = [0; BYTES_OF_A_DIGEST];

    from.read_exact(&mut before_the_levels)?;
    from.read_exact(&mut digest)?;

    if blake3::hash(&before_the_levels) != digest {
        return Err(Unread::Unreadable);
    }

    let mut reader = Reader::new(Kind::Panorama, &before_the_levels);

    let sun = reader.maybe(SunWithin::unpack)?;
    let from_afar = Texture::unpacked(reader.bytes()?)?;

    reader.end()?;

    let read_already = (BYTES_THAT_SAY_HOW_LONG + length + BYTES_OF_A_DIGEST) as u64;
    let levels = texture::read(from, bytes.saturating_sub(read_already), since)?;

    if !is_a_sky(&levels) || !is_seen_from_afar(&from_afar, (levels.width, levels.height)) {
        return Err(Unread::Unreadable);
    }

    Ok(SkyLevels {
        sun,
        from_afar,
        levels,
    })
}

pub fn unpacked(mut bytes: &[u8]) -> Result<Panorama> {
    let length = bytes.len() as u64;

    let SkyLevels {
        sun,
        from_afar,
        levels,
    } = read(&mut bytes, length, WHOLE).map_err(|_| unreadable())?;

    Ok(Panorama {
        sun,
        texture: levels.into(),
        from_afar,
    })
}

fn all_in_one_texture(bytes: &[u8]) -> Result<Panorama> {
    let mut reader = Reader::new(Kind::Panorama, bytes);

    let sun = reader.maybe(SunWithin::unpack)?;
    let texture = Texture::unpacked(reader.bytes()?).map_err(|_| reader.unreadable())?;

    reader.end()?;

    let Texture {
        coding,
        width,
        height,
        ref levels,
        laid,
        colours,
    } = texture;

    let left_out =
        Since::SidesOf(MOST_ACROSS_FROM_AFAR).level_of((width, height), levels.len() as u32);
    let (width, height) = Coding::level_of(width, height, left_out);

    Ok(Panorama {
        sun,
        from_afar: Texture {
            coding,
            width,
            height,
            levels: levels[left_out as usize..].to_vec(),
            laid,
            colours,
        },
        texture,
    })
}

pub fn with_what_is_seen_from_afar_apart(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let (says_how, sky) = bytes
        .split_at_checked(BYTES_THAT_SAY_HOW)
        .ok_or_else(unreadable)?;

    Ok([says_how, &packed(&all_in_one_texture(sky)?)].concat())
}

#[cfg(test)]
pub mod tests {
    use laurus_color::ColoursIn;
    use laurus_core::Coding;

    use super::{
        super::{
            tests::{in_radiance, plain_openexr, sunny},
            whole_sky,
        },
        BYTES_OF_A_DIGEST, BYTES_THAT_SAY_HOW, BYTES_THAT_SAY_HOW_LONG, Panorama, packed, read,
        unpacked, with_what_is_seen_from_afar_apart,
    };
    use crate::{
        packed::Writer,
        texture::{Since, Texture, Unread, apart::tests::with_right_digests as of_its_levels},
    };

    pub fn with_right_digests(bytes: &[u8]) -> Vec<u8> {
        let sealed = || {
            let (length, rest) = bytes.split_first_chunk::<BYTES_THAT_SAY_HOW_LONG>()?;

            let (before, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
            let (_, levels) = rest.split_at_checked(BYTES_OF_A_DIGEST)?;

            Some(
                [
                    length,
                    before,
                    blake3::hash(before).as_bytes(),
                    &of_its_levels(levels),
                ]
                .concat(),
            )
        };

        sealed().unwrap_or_else(|| bytes.to_vec())
    }

    pub fn all_in_one(sky: &Panorama, texture: &Texture) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.maybe(sky.sun.as_ref(), |writer, sun| sun.pack(writer));
        writer.bytes(&texture.packed());
        writer.done()
    }

    #[test]
    fn a_sky_kept_in_one_texture_is_read_as_it_was_and_from_afar_by_its_own_coarse_levels() {
        const SIDES: (u32, u32) = (1024, 512);

        let sunny = sunny(0.3, 0.9);
        let today = Panorama::from_source(&plain_openexr([SIDES.0, SIDES.1], &sunny)).expect("one");

        let in_one_texture = Texture {
            coding: Coding::SharedExponent,
            width: SIDES.0,
            height: SIDES.1,
            levels: (0..Coding::most_levels(SIDES.0, SIDES.1))
                .map(|level| {
                    let (width, height) = Coding::level_of(SIDES.0, SIDES.1, level);

                    vec![level as u8 + 1; (width * height * 4) as usize]
                })
                .collect(),
            laid: None,
            colours: ColoursIn::Working,
        };
        let before = [&[1, 0, 0, 0][..], &all_in_one(&today, &in_one_texture)].concat();

        let stepped = with_what_is_seen_from_afar_apart(before).expect("a sky of before");
        let (says_how, sky) = stepped.split_at(BYTES_THAT_SAY_HOW);
        let found = unpacked(sky).expect("a sky of today");

        assert_eq!(says_how, [1, 0, 0, 0]);
        assert!(found.sun.is_some());
        assert_eq!(found.sun, today.sun);
        assert_eq!(found.texture, in_one_texture);
        assert_eq!((found.from_afar.width, found.from_afar.height), (256, 128));
        assert_eq!(found.from_afar.levels[..], in_one_texture.levels[2..]);
        assert!(whole_sky(found.from_afar.width, found.from_afar.height).is_ok());
    }

    #[test]
    fn a_sky_is_read_since_a_level_and_nothing_finer_is_looked_at() {
        let sky = Panorama::from_source(&in_radiance([1024, 512], &|x, _| {
            [1.0 + (x / 64) as f32; 3]
        }))
        .expect("a sky");
        let whole = packed(&sky);
        let bytes = whole.len() as u64;
        let finer: usize = sky.texture.levels[..2].iter().map(Vec::len).sum();

        let coarse_alone = &whole[..whole.len() - finer];
        let found = read(&mut &coarse_alone[..], bytes, Since::Level(2)).expect("coarse levels");

        assert_eq!(found.levels.left_out, 2);
        assert_eq!((found.levels.width, found.levels.height), (1024, 512));
        assert_eq!(found.levels.held[..], sky.texture.levels[2..]);
        assert_eq!(found.from_afar, sky.from_afar);
        assert!(matches!(
            read(&mut &coarse_alone[..], bytes, Since::Level(1)),
            Err(Unread::Unreadable)
        ));
    }
}
