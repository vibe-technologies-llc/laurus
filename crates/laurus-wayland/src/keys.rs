use laurus_platform::{Button, Key};

const PLACED: [(u32, Key); 121] = [
    (1, Key::Escape),
    (2, Key::Digit1),
    (3, Key::Digit2),
    (4, Key::Digit3),
    (5, Key::Digit4),
    (6, Key::Digit5),
    (7, Key::Digit6),
    (8, Key::Digit7),
    (9, Key::Digit8),
    (10, Key::Digit9),
    (11, Key::Digit0),
    (12, Key::Minus),
    (13, Key::Equal),
    (14, Key::Backspace),
    (15, Key::Tab),
    (16, Key::KeyQ),
    (17, Key::KeyW),
    (18, Key::KeyE),
    (19, Key::KeyR),
    (20, Key::KeyT),
    (21, Key::KeyY),
    (22, Key::KeyU),
    (23, Key::KeyI),
    (24, Key::KeyO),
    (25, Key::KeyP),
    (26, Key::BracketLeft),
    (27, Key::BracketRight),
    (28, Key::Enter),
    (29, Key::ControlLeft),
    (30, Key::KeyA),
    (31, Key::KeyS),
    (32, Key::KeyD),
    (33, Key::KeyF),
    (34, Key::KeyG),
    (35, Key::KeyH),
    (36, Key::KeyJ),
    (37, Key::KeyK),
    (38, Key::KeyL),
    (39, Key::Semicolon),
    (40, Key::Quote),
    (41, Key::Backquote),
    (42, Key::ShiftLeft),
    (43, Key::Backslash),
    (44, Key::KeyZ),
    (45, Key::KeyX),
    (46, Key::KeyC),
    (47, Key::KeyV),
    (48, Key::KeyB),
    (49, Key::KeyN),
    (50, Key::KeyM),
    (51, Key::Comma),
    (52, Key::Period),
    (53, Key::Slash),
    (54, Key::ShiftRight),
    (55, Key::NumpadMultiply),
    (56, Key::AltLeft),
    (57, Key::Space),
    (58, Key::CapsLock),
    (59, Key::F1),
    (60, Key::F2),
    (61, Key::F3),
    (62, Key::F4),
    (63, Key::F5),
    (64, Key::F6),
    (65, Key::F7),
    (66, Key::F8),
    (67, Key::F9),
    (68, Key::F10),
    (69, Key::NumLock),
    (70, Key::ScrollLock),
    (71, Key::Numpad7),
    (72, Key::Numpad8),
    (73, Key::Numpad9),
    (74, Key::NumpadSubtract),
    (75, Key::Numpad4),
    (76, Key::Numpad5),
    (77, Key::Numpad6),
    (78, Key::NumpadAdd),
    (79, Key::Numpad1),
    (80, Key::Numpad2),
    (81, Key::Numpad3),
    (82, Key::Numpad0),
    (83, Key::NumpadDecimal),
    (86, Key::IntlBackslash),
    (87, Key::F11),
    (88, Key::F12),
    (89, Key::IntlRo),
    (96, Key::NumpadEnter),
    (97, Key::ControlRight),
    (98, Key::NumpadDivide),
    (99, Key::PrintScreen),
    (100, Key::AltRight),
    (102, Key::Home),
    (103, Key::ArrowUp),
    (104, Key::PageUp),
    (105, Key::ArrowLeft),
    (106, Key::ArrowRight),
    (107, Key::End),
    (108, Key::ArrowDown),
    (109, Key::PageDown),
    (110, Key::Insert),
    (111, Key::Delete),
    (117, Key::NumpadEqual),
    (119, Key::Pause),
    (121, Key::NumpadComma),
    (124, Key::IntlYen),
    (125, Key::SuperLeft),
    (126, Key::SuperRight),
    (127, Key::ContextMenu),
    (183, Key::F13),
    (184, Key::F14),
    (185, Key::F15),
    (186, Key::F16),
    (187, Key::F17),
    (188, Key::F18),
    (189, Key::F19),
    (190, Key::F20),
    (191, Key::F21),
    (192, Key::F22),
    (193, Key::F23),
    (194, Key::F24),
];
pub const LEFT_BUTTON: u32 = 0x110;
pub const RIGHT_BUTTON: u32 = 0x111;
pub const MIDDLE_BUTTON: u32 = 0x112;
pub const BACK_BUTTON: u32 = 0x113;
const EXTRA_BUTTON: u32 = 0x114;

pub fn code_of(key: Key) -> Option<u32> {
    if let Key::Unplaced { code } = key {
        return Some(code);
    }

    PLACED
        .iter()
        .find(|(_, placed)| *placed == key)
        .map(|(code, _)| *code)
}

pub fn key_at(code: u32) -> Key {
    PLACED
        .binary_search_by_key(&code, |(placed, _)| *placed)
        .map_or(Key::Unplaced { code }, |index| PLACED[index].1)
}

pub const fn button_of(code: u32) -> Button {
    match code {
        LEFT_BUTTON => Button::Left,
        RIGHT_BUTTON => Button::Right,
        MIDDLE_BUTTON => Button::Middle,
        BACK_BUTTON => Button::Back,
        EXTRA_BUTTON => Button::Forward,
        code => Button::Other { code },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use laurus_platform::{Button, Key};

    use super::{PLACED, button_of, key_at};

    #[test]
    fn the_table_is_in_the_order_its_search_needs() {
        assert!(PLACED.is_sorted_by_key(|(code, _)| *code));
    }

    #[test]
    fn no_code_and_no_key_is_placed_twice() {
        let codes: BTreeSet<u32> = PLACED.iter().map(|(code, _)| *code).collect();
        let keys: BTreeSet<Key> = PLACED.iter().map(|(_, key)| *key).collect();

        assert_eq!(codes.len(), PLACED.len());
        assert_eq!(keys.len(), PLACED.len());
    }

    #[test]
    fn every_placed_code_answers_its_key() {
        for (code, key) in PLACED {
            assert_eq!(key_at(code), key);
        }
    }

    #[test]
    fn the_keys_a_game_moves_with_sit_where_the_kernel_puts_them() {
        assert_eq!(key_at(17), Key::KeyW);
        assert_eq!(key_at(30), Key::KeyA);
        assert_eq!(key_at(31), Key::KeyS);
        assert_eq!(key_at(32), Key::KeyD);
        assert_eq!(key_at(57), Key::Space);
        assert_eq!(key_at(1), Key::Escape);
        assert_eq!(key_at(42), Key::ShiftLeft);
    }

    #[test]
    fn a_code_the_table_does_not_place_keeps_its_number() {
        assert_eq!(key_at(0), Key::Unplaced { code: 0 });
        assert_eq!(key_at(84), Key::Unplaced { code: 84 });
        assert_eq!(key_at(240), Key::Unplaced { code: 240 });
    }

    #[test]
    fn a_pointer_button_is_named_or_keeps_its_number() {
        assert_eq!(button_of(0x110), Button::Left);
        assert_eq!(button_of(0x111), Button::Right);
        assert_eq!(button_of(0x112), Button::Middle);
        assert_eq!(button_of(0x113), Button::Back);
        assert_eq!(button_of(0x114), Button::Forward);
        assert_eq!(button_of(0x115), Button::Other { code: 0x115 });
    }
}
