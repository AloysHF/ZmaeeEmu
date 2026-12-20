//! Standalone keyboard-to-guest-key mapping.
//!
//! The layout and `--remap GUEST_KEY:KEY` syntax match CoolbarEmu: arrows
//! move, Space/Enter confirm, Z/X are the soft keys, and the digits and
//! symbol keys cover the phone keypad.

use std::str::FromStr;

use minifb::Key;

use crate::mtk;

const DEFAULT_KEY_MAP: &[(u32, &[Key])] = &[
    (0, &[Key::Key0]),
    (1, &[Key::Key1]),
    (2, &[Key::Key2]),
    (3, &[Key::Key3]),
    (4, &[Key::Key4]),
    (5, &[Key::Key5]),
    (6, &[Key::Key6]),
    (7, &[Key::Key7]),
    (8, &[Key::Key8]),
    (9, &[Key::Key9]),
    (mtk::SOFT_LEFT, &[Key::Z]),
    (mtk::SOFT_RIGHT, &[Key::X, Key::Backspace, Key::Escape]),
    (mtk::CENTER, &[Key::Space, Key::Enter, Key::NumPadEnter]),
    (mtk::LEFT, &[Key::Left]),
    (mtk::RIGHT, &[Key::Right]),
    (mtk::UP, &[Key::Up]),
    (mtk::DOWN, &[Key::Down]),
    (mtk::STAR, &[Key::S]),
    (mtk::POUND, &[Key::D]),
    (mtk::CALL, &[Key::Tab]),
];

/// One `--remap GUEST_KEY:KEY` entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RemapSpec {
    guest_key: u32,
    key: Key,
}

impl std::fmt::Display for RemapSpec {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}:{}",
            guest_key_name(self.guest_key),
            key_name(self.key)
        )
    }
}

impl FromStr for RemapSpec {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (guest_key, key) = value
            .split_once(':')
            .ok_or_else(|| "expected GUEST_KEY:KEY, for example enter:space".to_string())?;
        let guest_key = parse_guest_key(guest_key.trim())?;
        let key = parse_key(key.trim())?;
        Ok(Self { guest_key, key })
    }
}

/// Maps host keyboard state onto guest keys using the default table plus
/// any user-supplied remappings.
pub(crate) struct KeyboardMapper {
    mappings: Vec<(u32, Vec<Key>)>,
}

impl KeyboardMapper {
    pub(crate) fn new(remappings: &[RemapSpec]) -> Self {
        let mut mappings: Vec<(u32, Vec<Key>)> = DEFAULT_KEY_MAP
            .iter()
            .map(|&(guest_key, keys)| (guest_key, keys.to_vec()))
            .collect();
        for remapping in remappings {
            if let Some((_, keys)) = mappings
                .iter_mut()
                .find(|(guest_key, _)| *guest_key == remapping.guest_key)
            {
                keys.clear();
                keys.push(remapping.key);
            }
        }
        Self { mappings }
    }

    /// Guest keys currently held on the host keyboard.
    pub(crate) fn pressed_keys(&self, is_key_down: impl Fn(Key) -> bool) -> Vec<u32> {
        let mut keys = Vec::new();
        for &(guest_key, ref host_keys) in &self.mappings {
            if host_keys.iter().any(|&key| is_key_down(key)) {
                keys.push(guest_key);
            }
        }
        keys
    }
}

fn parse_guest_key(name: &str) -> Result<u32, String> {
    match name.to_ascii_lowercase().as_str() {
        "0" => Ok(0),
        "1" => Ok(1),
        "2" => Ok(2),
        "3" => Ok(3),
        "4" => Ok(4),
        "5" => Ok(5),
        "6" => Ok(6),
        "7" => Ok(7),
        "8" => Ok(8),
        "9" => Ok(9),
        "q" => Ok(mtk::SOFT_LEFT),
        "e" => Ok(mtk::SOFT_RIGHT),
        "enter" => Ok(mtk::CENTER),
        "left" => Ok(mtk::LEFT),
        "right" => Ok(mtk::RIGHT),
        "up" => Ok(mtk::UP),
        "down" => Ok(mtk::DOWN),
        "call" => Ok(mtk::CALL),
        "n" => Ok(mtk::STAR),
        "m" => Ok(mtk::POUND),
        _ => Err(format!(
            "unknown guest key '{name}'; expected 0-9, q, e, enter, left, right, up, down, call, n, or m"
        )),
    }
}

fn guest_key_name(guest_key: u32) -> &'static str {
    match guest_key {
        0 => "0",
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        6 => "6",
        7 => "7",
        8 => "8",
        9 => "9",
        mtk::SOFT_LEFT => "q",
        mtk::SOFT_RIGHT => "e",
        mtk::CENTER => "enter",
        mtk::LEFT => "left",
        mtk::RIGHT => "right",
        mtk::UP => "up",
        mtk::DOWN => "down",
        mtk::STAR => "n",
        mtk::POUND => "m",
        mtk::CALL => "call",
        _ => "?",
    }
}

fn key_name(key: Key) -> &'static str {
    match key {
        Key::Key0 => "0",
        Key::Key1 => "1",
        Key::Key2 => "2",
        Key::Key3 => "3",
        Key::Key4 => "4",
        Key::Key5 => "5",
        Key::Key6 => "6",
        Key::Key7 => "7",
        Key::Key8 => "8",
        Key::Key9 => "9",
        Key::A => "a",
        Key::B => "b",
        Key::C => "c",
        Key::D => "d",
        Key::E => "e",
        Key::F => "f",
        Key::G => "g",
        Key::H => "h",
        Key::I => "i",
        Key::J => "j",
        Key::K => "k",
        Key::L => "l",
        Key::M => "m",
        Key::N => "n",
        Key::O => "o",
        Key::P => "p",
        Key::Q => "q",
        Key::R => "r",
        Key::S => "s",
        Key::T => "t",
        Key::U => "u",
        Key::V => "v",
        Key::W => "w",
        Key::X => "x",
        Key::Y => "y",
        Key::Z => "z",
        Key::F1 => "f1",
        Key::F2 => "f2",
        Key::F3 => "f3",
        Key::F4 => "f4",
        Key::F5 => "f5",
        Key::F6 => "f6",
        Key::F7 => "f7",
        Key::F8 => "f8",
        Key::F9 => "f9",
        Key::F10 => "f10",
        Key::F11 => "f11",
        Key::F12 => "f12",
        Key::Up => "up",
        Key::Down => "down",
        Key::Left => "left",
        Key::Right => "right",
        Key::Space => "space",
        Key::Enter => "enter",
        Key::Backspace => "backspace",
        Key::Tab => "tab",
        Key::Delete => "delete",
        Key::Home => "home",
        Key::End => "end",
        Key::PageUp => "pageup",
        Key::PageDown => "pagedown",
        Key::LeftShift => "leftshift",
        Key::RightShift => "rightshift",
        Key::LeftCtrl => "leftctrl",
        Key::RightCtrl => "rightctrl",
        Key::LeftAlt => "leftalt",
        Key::RightAlt => "rightalt",
        _ => "?",
    }
}

fn parse_key(name: &str) -> Result<Key, String> {
    let normalized = name.to_ascii_lowercase();
    let key = match normalized.as_str() {
        "a" => Key::A,
        "b" => Key::B,
        "c" => Key::C,
        "d" => Key::D,
        "e" => Key::E,
        "f" => Key::F,
        "g" => Key::G,
        "h" => Key::H,
        "i" => Key::I,
        "j" => Key::J,
        "k" => Key::K,
        "l" => Key::L,
        "m" => Key::M,
        "n" => Key::N,
        "o" => Key::O,
        "p" => Key::P,
        "q" => Key::Q,
        "r" => Key::R,
        "s" => Key::S,
        "t" => Key::T,
        "u" => Key::U,
        "v" => Key::V,
        "w" => Key::W,
        "x" => Key::X,
        "y" => Key::Y,
        "z" => Key::Z,
        "0" => Key::Key0,
        "1" => Key::Key1,
        "2" => Key::Key2,
        "3" => Key::Key3,
        "4" => Key::Key4,
        "5" => Key::Key5,
        "6" => Key::Key6,
        "7" => Key::Key7,
        "8" => Key::Key8,
        "9" => Key::Key9,
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "backspace" => Key::Backspace,
        "tab" => Key::Tab,
        "delete" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "leftshift" => Key::LeftShift,
        "rightshift" => Key::RightShift,
        "leftctrl" => Key::LeftCtrl,
        "rightctrl" => Key::RightCtrl,
        "leftalt" => Key::LeftAlt,
        "rightalt" => Key::RightAlt,
        "escape" | "esc" => {
            return Err("escape is reserved for exiting the standalone emulator".to_string());
        }
        _ => return Err(format!("unknown key '{name}'")),
    };
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remap(value: &str) -> RemapSpec {
        value.parse().unwrap()
    }

    #[test]
    fn default_mapping_covers_all_guest_keys() {
        let mapper = KeyboardMapper::new(&[]);
        assert_eq!(
            mapper.pressed_keys(|_| true),
            DEFAULT_KEY_MAP
                .iter()
                .map(|&(guest_key, _)| guest_key)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn remapping_replaces_the_default_keys() {
        let mapper = KeyboardMapper::new(&[remap("enter:space")]);
        assert_eq!(mapper.pressed_keys(|key| key == Key::Space), [mtk::CENTER]);
        assert!(mapper.pressed_keys(|key| key == Key::Enter).is_empty());
        assert!(mapper
            .pressed_keys(|key| key == Key::NumPadEnter)
            .is_empty());
    }

    #[test]
    fn last_duplicate_remapping_wins() {
        let mapper = KeyboardMapper::new(&[remap("enter:f1"), remap("enter:f2")]);
        assert!(mapper.pressed_keys(|key| key == Key::F1).is_empty());
        assert_eq!(mapper.pressed_keys(|key| key == Key::F2), [mtk::CENTER]);
    }

    #[test]
    fn remapping_replaces_all_default_host_keys_of_a_guest() {
        let mapper = KeyboardMapper::new(&[remap("e:f1")]);
        assert_eq!(mapper.pressed_keys(|key| key == Key::F1), [mtk::SOFT_RIGHT]);
        for default in [Key::X, Key::Backspace, Key::Escape] {
            assert!(mapper.pressed_keys(|key| key == default).is_empty());
        }
    }

    #[test]
    fn parser_accepts_all_guest_key_names() {
        for name in [
            "0", "1", "9", "q", "e", "enter", "left", "right", "up", "down", "call", "n", "m",
        ] {
            assert!(format!("{name}:space").parse::<RemapSpec>().is_ok());
        }
    }

    #[test]
    fn parser_rejects_invalid_specs_and_reserved_escape() {
        assert!("enter".parse::<RemapSpec>().is_err());
        assert!("a:space".parse::<RemapSpec>().is_err());
        assert!("enter:not-a-key".parse::<RemapSpec>().is_err());
        assert!("enter:escape".parse::<RemapSpec>().is_err());
        assert!("enter:esc".parse::<RemapSpec>().is_err());
    }
}
