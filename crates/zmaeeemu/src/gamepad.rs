//! Physical gamepad-to-guest-key mapping via gilrs.
//!
//! The layout mirrors the libretro core's RetroPad mapping one-to-one: D-pad
//! and sticks move, South/East/Start confirm, North plus the left shoulder is
//! the left soft key, West plus the right shoulder is the right soft key, L2
//! sends `*`, R2 sends `#`, the left stick click calls, and holding Select
//! engages the number layer.

use gilrs::{Axis, Button, EventType, Gilrs};

use crate::mtk;

const STICK_DEADZONE: f32 = 0.5;

/// Polls the first connected physical gamepad and maps it onto MTK keys.
pub(crate) struct GamepadMapper {
    gilrs: Option<Gilrs>,
}

impl GamepadMapper {
    pub(crate) fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => {
                log::info!("Gamepad support enabled");
                Some(gilrs)
            }
            Err(error) => {
                log::warn!("Gamepad support unavailable: {error}");
                None
            }
        };
        Self { gilrs }
    }

    /// MTK key codes currently held on the first connected pad.
    pub(crate) fn pressed_keys(&mut self) -> Vec<u32> {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return Vec::new();
        };

        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::Connected => {
                    log::info!("Gamepad connected: {}", gilrs.gamepad(event.id).name());
                }
                EventType::Disconnected => {
                    log::info!("Gamepad disconnected: {}", event.id);
                }
                _ => {}
            }
        }

        for (_id, gamepad) in gilrs.gamepads() {
            if !gamepad.is_connected() {
                continue;
            }
            return map_guest_keys(
                |button| gamepad.is_pressed(button),
                |axis| gamepad.value(axis),
            );
        }
        Vec::new()
    }
}

/// Maps pad buttons and axes onto MTK key codes.
fn map_guest_keys(is_pressed: impl Fn(Button) -> bool, axis: impl Fn(Axis) -> f32) -> Vec<u32> {
    let stick_up =
        axis(Axis::LeftStickY) > STICK_DEADZONE || axis(Axis::RightStickY) > STICK_DEADZONE;
    let stick_down =
        axis(Axis::LeftStickY) < -STICK_DEADZONE || axis(Axis::RightStickY) < -STICK_DEADZONE;
    let stick_left =
        axis(Axis::LeftStickX) < -STICK_DEADZONE || axis(Axis::RightStickX) < -STICK_DEADZONE;
    let stick_right =
        axis(Axis::LeftStickX) > STICK_DEADZONE || axis(Axis::RightStickX) > STICK_DEADZONE;

    let up = is_pressed(Button::DPadUp) || stick_up;
    let down = is_pressed(Button::DPadDown) || stick_down;
    let left = is_pressed(Button::DPadLeft) || stick_left;
    let right = is_pressed(Button::DPadRight) || stick_right;

    // Number layer: directions are 1-4 (up, down, left, right), face buttons
    // are 5-8 (East, South, North, West), Start is 9, and either shoulder is
    // 0. Select suppresses normal keys while held and sends nothing alone.
    if is_pressed(Button::Select) {
        let mut digits = Vec::new();
        let mut push = |pressed: bool, digit: u32| {
            if pressed {
                digits.push(digit);
            }
        };
        push(up, 1);
        push(down, 2);
        push(left, 3);
        push(right, 4);
        push(is_pressed(Button::East), 5);
        push(is_pressed(Button::South), 6);
        push(is_pressed(Button::North), 7);
        push(is_pressed(Button::West), 8);
        push(is_pressed(Button::Start), 9);
        push(
            is_pressed(Button::LeftTrigger) || is_pressed(Button::RightTrigger),
            0,
        );
        digits.sort_unstable();
        digits.dedup();
        return digits;
    }

    let mut keys = Vec::new();
    if up {
        keys.push(mtk::UP);
    }
    if down {
        keys.push(mtk::DOWN);
    }
    if left {
        keys.push(mtk::LEFT);
    }
    if right {
        keys.push(mtk::RIGHT);
    }
    // A/B/Start all confirm.
    if is_pressed(Button::South) || is_pressed(Button::East) || is_pressed(Button::Start) {
        keys.push(mtk::CENTER);
    }
    // X plus the left shoulder duplicate the left soft key.
    if is_pressed(Button::North) || is_pressed(Button::LeftTrigger) {
        keys.push(mtk::SOFT_LEFT);
    }
    // Y plus the right shoulder duplicate the right soft key.
    if is_pressed(Button::West) || is_pressed(Button::RightTrigger) {
        keys.push(mtk::SOFT_RIGHT);
    }
    if is_pressed(Button::LeftTrigger2) {
        keys.push(mtk::STAR);
    }
    if is_pressed(Button::RightTrigger2) {
        keys.push(mtk::POUND);
    }
    // The left stick click (L3) carries the extra call key.
    if is_pressed(Button::LeftThumb) {
        keys.push(mtk::CALL);
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_MTK_KEYS: [u32; 20] = [
        0,
        1,
        2,
        3,
        4,
        5,
        6,
        7,
        8,
        9,
        mtk::SOFT_LEFT,
        mtk::SOFT_RIGHT,
        mtk::UP,
        mtk::DOWN,
        mtk::LEFT,
        mtk::RIGHT,
        mtk::CALL,
        mtk::STAR,
        mtk::POUND,
        mtk::CENTER,
    ];

    fn none_pressed(_button: Button) -> bool {
        false
    }

    fn zero_axis(_axis: Axis) -> f32 {
        0.0
    }

    #[test]
    fn idle_pad_reports_no_keys() {
        assert!(map_guest_keys(none_pressed, zero_axis).is_empty());
    }

    #[test]
    fn sticks_past_deadzone_map_to_directions() {
        let keys = map_guest_keys(none_pressed, |axis| match axis {
            Axis::LeftStickY => 0.8,
            Axis::LeftStickX => -0.9,
            _ => 0.0,
        });
        assert_eq!(keys, [mtk::UP, mtk::LEFT]);
    }

    #[test]
    fn face_buttons_and_shoulders_follow_retropad_layout() {
        assert_eq!(
            map_guest_keys(|b| b == Button::South, zero_axis),
            [mtk::CENTER]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::East, zero_axis),
            [mtk::CENTER]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::Start, zero_axis),
            [mtk::CENTER]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::North, zero_axis),
            [mtk::SOFT_LEFT]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::LeftTrigger, zero_axis),
            [mtk::SOFT_LEFT]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::West, zero_axis),
            [mtk::SOFT_RIGHT]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::RightTrigger, zero_axis),
            [mtk::SOFT_RIGHT]
        );
    }

    #[test]
    fn triggers_and_stick_click_map_to_star_pound_and_call() {
        assert_eq!(
            map_guest_keys(|b| b == Button::LeftTrigger2, zero_axis),
            [mtk::STAR]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::RightTrigger2, zero_axis),
            [mtk::POUND]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::LeftThumb, zero_axis),
            [mtk::CALL]
        );
    }

    #[test]
    fn number_layer_maps_digits() {
        for (button, digit) in [
            (Button::DPadUp, 1),
            (Button::DPadDown, 2),
            (Button::DPadLeft, 3),
            (Button::DPadRight, 4),
            (Button::East, 5),
            (Button::South, 6),
            (Button::North, 7),
            (Button::West, 8),
            (Button::Start, 9),
            (Button::LeftTrigger, 0),
            (Button::RightTrigger, 0),
        ] {
            assert_eq!(
                map_guest_keys(|b| b == Button::Select || b == button, zero_axis),
                [digit],
                "{button:?} should map to digit {digit}"
            );
        }
    }

    #[test]
    fn number_layer_suppresses_normal_keys_and_select_is_pure_modifier() {
        assert_eq!(
            map_guest_keys(|b| b == Button::Select || b == Button::North, zero_axis),
            [7]
        );
        assert_eq!(
            map_guest_keys(|b| b == Button::Select || b == Button::LeftThumb, zero_axis),
            Vec::<u32>::new()
        );
        assert!(map_guest_keys(|b| b == Button::Select, zero_axis).is_empty());
    }

    #[test]
    fn every_mtk_key_is_reachable_from_the_pad() {
        let buttons = [
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
            Button::South,
            Button::East,
            Button::North,
            Button::West,
            Button::Start,
            Button::Select,
            Button::LeftTrigger,
            Button::RightTrigger,
            Button::LeftTrigger2,
            Button::RightTrigger2,
            Button::LeftThumb,
        ];
        let mut reached = Vec::new();
        for button in buttons {
            for keys in [
                map_guest_keys(|b| b == button, zero_axis),
                map_guest_keys(|b| b == Button::Select || b == button, zero_axis),
            ] {
                for key in keys {
                    if !reached.contains(&key) {
                        reached.push(key);
                    }
                }
            }
        }
        for key in ALL_MTK_KEYS {
            assert!(reached.contains(&key), "MTK key {key} not reachable");
        }
    }
}
