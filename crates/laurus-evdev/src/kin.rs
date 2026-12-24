use std::{
    fs,
    path::{Path, PathBuf},
};

use evdev::{AbsoluteAxisCode as Axis, PropType};

const TURNS: [Axis; 3] = [Axis::ABS_RX, Axis::ABS_RY, Axis::ABS_RZ];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kin {
    parent: Option<PathBuf>,
    unique: String,
    port: String,
}

pub fn has_bit(words: &str, bit: usize) -> bool {
    let a_word = usize::BITS as usize;

    words
        .split_whitespace()
        .rev()
        .nth(bit / a_word)
        .and_then(|word| usize::from_str_radix(word, 16).ok())
        .is_some_and(|word| word >> (bit % a_word) & 1 == 1)
}

fn line_in(file: PathBuf) -> String {
    fs::read_to_string(file)
        .map(|line| line.trim().to_owned())
        .unwrap_or_default()
}

pub fn feels_its_turning(properties: &str, axes: &str) -> bool {
    has_bit(properties, PropType::ACCELEROMETER.0.into())
        && TURNS.iter().all(|axis| has_bit(axes, axis.0.into()))
}

pub fn is_of_motion(described: &Path) -> bool {
    feels_its_turning(
        &line_in(described.join("properties")),
        &line_in(described.join("capabilities/abs")),
    )
}

impl Kin {
    pub fn of(described: &Path) -> Self {
        Self {
            parent: fs::canonicalize(described.join("device")).ok(),
            unique: line_in(described.join("uniq")),
            port: line_in(described.join("phys")),
        }
    }

    pub fn parent(&self) -> Option<&Path> {
        self.parent.as_deref()
    }

    pub fn is_one_pad_with(&self, other: &Self) -> bool {
        if let (Some(parent), Some(of_the_other)) = (&self.parent, &other.parent) {
            parent == of_the_other
        } else if !self.unique.is_empty() && !other.unique.is_empty() {
            self.unique == other.unique
        } else {
            !self.port.is_empty() && self.port == other.port
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kin, feels_its_turning, has_bit};

    fn kin(parent: &str, unique: &str, port: &str) -> Kin {
        Kin {
            parent: (!parent.is_empty()).then(|| parent.into()),
            unique: unique.to_owned(),
            port: port.to_owned(),
        }
    }

    #[test]
    fn a_key_is_found_among_the_words_the_kernel_writes() {
        let of_a_pad = "7cdb000000000000 0 0 0 0";
        let of_a_mouse = "1f0000 0 0 0 0";

        assert!(has_bit(of_a_pad, 0x130));
        assert!(!has_bit(of_a_pad, 0x132));
        assert!(!has_bit(of_a_mouse, 0x130));
        assert!(has_bit(of_a_mouse, 0x110));
        assert!(!has_bit("", 0x130));
        assert!(!has_bit("this is text", 0x130));
    }

    #[test]
    fn what_feels_its_turning_is_told_from_a_pad_and_from_what_feels_only_its_weight() {
        assert!(feels_its_turning("40", "3f"));
        assert!(!feels_its_turning("40", "7"));
        assert!(!feels_its_turning("0", "3003f"));
        assert!(!feels_its_turning("", ""));
    }

    #[test]
    fn two_pads_of_one_make_are_each_paired_with_what_the_kernel_says_is_theirs() {
        let by_parent = [kin("/a", "", ""), kin("/b", "", "")];
        let by_name = [kin("", "aa:bb", "usb-1"), kin("", "aa:cc", "usb-1")];
        let by_port = [kin("", "", "usb-1"), kin("", "", "usb-2")];

        for [first, second] in [by_parent, by_name, by_port] {
            assert!(first.is_one_pad_with(&first.clone()));
            assert!(second.is_one_pad_with(&second.clone()));
            assert!(!first.is_one_pad_with(&second));
        }
    }

    #[test]
    fn what_is_known_of_neither_or_differs_where_it_counts_most_is_no_pair() {
        let nothing = kin("", "", "");
        let by_cable = kin("/a", "aa:bb", "usb-1");
        let by_air = kin("/b", "aa:bb", "");

        assert!(!nothing.is_one_pad_with(&nothing));
        assert!(!by_cable.is_one_pad_with(&by_air));
        assert!(by_air.is_one_pad_with(&kin("", "aa:bb", "")));
    }
}
