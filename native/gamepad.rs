// SPDX-License-Identifier: GPL-3.0-only
//! Snapshot per-tick state instead of lending an engine device to an async task.
use super::{key_is_set, rv_Input, rv_Vec2};
use lantern_engine::GamepadButton;
#[cfg(not(target_arch = "wasm32"))]
use lantern_engine::{GamepadAxis, Input};

use super::replay_format::BUTTONS;
const AXES: [&str; 6] = [
    "LeftX",
    "LeftY",
    "RightX",
    "RightY",
    "LeftTrigger",
    "RightTrigger",
];

#[derive(Clone, Copy, Default)]
pub(super) struct Gamepad {
    pub(super) down: u32,
    pub(super) pressed: u32,
    pub(super) released: u32,
    pub(super) axes: [f32; 6],
}

impl Gamepad {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn snapshot(input: &Input, previous: u32) -> Self {
        let mut pad = Gamepad::default();
        for axis in GamepadAxis::ALL {
            let value = input.gamepad_axis(axis);
            if input.gamepad_connected() && value.is_finite() {
                let min = match axis {
                    GamepadAxis::LeftTrigger | GamepadAxis::RightTrigger => 0.0,
                    _ => -1.0,
                };
                pad.axes[axis as usize] = value.clamp(min, 1.0);
            }
        }
        for button in GamepadButton::ALL {
            let mask = 1 << button as usize;
            if input.gamepad_connected() && input.gamepad_down(button) {
                pad.down |= mask;
            }
            if input.gamepad_pressed(button) {
                pad.pressed |= mask;
            }
            if input.gamepad_released(button) {
                pad.released |= mask;
            }
        }
        pad.finish(previous)
    }

    pub(super) fn finish(self, previous: u32) -> Self {
        let mut pad = self;
        // Engines with 26 buttons lack virtual triggers and stick directions.
        // Preserve extra mid-tick edges when the newer engine supplies them.
        let [x, y, _, _, left, right] = pad.axes;
        for (offset, active) in [
            left >= 0.5,
            right >= 0.5,
            y <= -0.55,
            y >= 0.55,
            x <= -0.55,
            x >= 0.55,
        ]
        .into_iter()
        .enumerate()
        {
            if active {
                pad.down |= 1 << (26 + offset);
            }
        }
        pad.pressed |= pad.down & !previous;
        pad.released |= (previous | pad.pressed) & !pad.down;
        pad
    }

    fn button(bits: u32, name: &str) -> bool {
        BUTTONS
            .iter()
            .position(|&button| button == name)
            .is_some_and(|bit| bits & (1 << bit) != 0)
    }

    fn stick(&self, index: usize) -> rv_Vec2 {
        rv_Vec2 {
            p_x: self.axes[index],
            p_y: self.axes[index + 1],
        }
    }
}

pub async fn rv_gamepad_down(input: rv_Input, name: String) -> bool {
    Gamepad::button(input.pad.down, &name)
}

pub async fn rv_gamepad_pressed(input: rv_Input, name: String) -> bool {
    Gamepad::button(input.pad.pressed, &name)
}

pub async fn rv_gamepad_released(input: rv_Input, name: String) -> bool {
    Gamepad::button(input.pad.released, &name)
}

pub async fn rv_gamepad_axis(input: rv_Input, name: String) -> f32 {
    AXES.iter()
        .position(|&axis| axis == name)
        .map_or(0.0, |i| input.pad.axes[i])
}

pub async fn rv_left_stick(input: rv_Input, dead_zone: f32) -> rv_Vec2 {
    super::rv_dead_zone(input.pad.stick(0), dead_zone).await
}

pub async fn rv_right_stick(input: rv_Input, dead_zone: f32) -> rv_Vec2 {
    super::rv_dead_zone(input.pad.stick(2), dead_zone).await
}

/// Give digital input priority and normalize diagonals. A centered stick
/// must not move the character when a player releases the keyboard.
pub async fn rv_movement(input: rv_Input) -> rv_Vec2 {
    let held = |arrow: &str, letter: &str, button: GamepadButton| {
        (key_is_set(input.down, arrow)
            || key_is_set(input.down, letter)
            || (input.pad.down & (1 << button as usize)) != 0) as u8
    };
    let left = held("Left", "A", GamepadButton::DpadLeft);
    let right = held("Right", "D", GamepadButton::DpadRight);
    let up = held("Up", "W", GamepadButton::DpadUp);
    let down = held("Down", "S", GamepadButton::DpadDown);
    if (left | right | up | down) != 0 {
        super::rv_normalize(rv_Vec2 {
            p_x: right as f32 - left as f32,
            p_y: down as f32 - up as f32,
        })
        .await
    } else {
        rv_left_stick(input, 0.18).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rv_Frame, rv_frame, rv_released, App};
    use lantern_engine::{Audio, EngineControl, Game, Key};

    fn device() -> Input {
        let mut input = Input::default();
        #[cfg(lantern_gamepad_edges)]
        input.set_gamepad_connected(true, Some("test pad"));
        #[cfg(not(lantern_gamepad_edges))]
        input.set_gamepad_connected(true);
        input
    }

    fn hold(input: &mut Input, button: GamepadButton) {
        #[cfg(lantern_gamepad_edges)]
        input.set_gamepad_button_down(button, true);
        #[cfg(not(lantern_gamepad_edges))]
        input.set_gamepad_button(button, true);
    }

    #[test]
    fn maps_all_buttons_and_axis_names() {
        for button in GamepadButton::ALL.into_iter().take(26) {
            let mut input = device();
            hold(&mut input, button);
            let pad = Gamepad::snapshot(&input, 0);
            let name = format!("{button:?}");
            assert!(Gamepad::button(pad.down, &name));
            assert!(Gamepad::button(pad.pressed, &name));
            assert!(!Gamepad::button(pad.released, &name));
            assert_eq!(pad.down.count_ones(), 1);
            let gone = Gamepad::snapshot(&Input::default(), pad.down);
            assert_eq!(gone.down, 0);
            assert_eq!(gone.released, pad.down);
        }
        for axis in GamepadAxis::ALL {
            assert_eq!(AXES[axis as usize], format!("{axis:?}"));
        }
    }

    #[test]
    fn preserves_edges_and_scales_sticks_in_the_callback() {
        let mut controls = EngineControl::default();
        let mut audio = Audio::new(44100, 1.0);
        let mut app = App {
            adaptive: false,
            input: crate::replay::Stream::Live,
            elapsed: 0.0,
            state: Some(0u64),
            callback: |_: rv_Frame, event: rv_Input, step: u64| async move {
                assert_eq!(step, event.p_frame);
                let motion = rv_movement(event.clone()).await;
                let held = |name: &str| Gamepad::button(event.pad.down, name);
                match step {
                    0 => {
                        let diagonal = 1.0 / 2.0_f32.sqrt();
                        assert_eq!(motion.p_x, -diagonal);
                        assert_eq!(motion.p_y, -diagonal);
                        assert!(event.p_gamepad && held("South") && held("DpadUp"));
                        assert!(rv_gamepad_pressed(event.clone(), "South".into()).await);
                        assert!(rv_gamepad_pressed(event.clone(), "RightTrigger".into()).await);
                        assert!(held("LeftStickRight"));
                        assert_eq!(rv_gamepad_axis(event.clone(), "LeftX".into()).await, 0.75);
                        assert_eq!(rv_left_stick(event.clone(), 0.5).await.p_x, 0.5);
                    }
                    1 => {
                        assert!(rv_released(event.clone(), "A".into()).await);
                        assert!(rv_gamepad_released(event.clone(), "South".into()).await);
                        assert!(rv_gamepad_released(event.clone(), "RightTrigger".into()).await);
                        assert_eq!(motion.p_x, (0.75 - 0.18) / (1.0 - 0.18));
                        assert_eq!(motion.p_y, 0.0);
                        assert_eq!(rv_right_stick(event.clone(), 0.18).await.p_x, 0.0);
                    }
                    2 => {
                        assert!(!event.p_gamepad);
                        assert!(rv_gamepad_released(event.clone(), "LeftStickRight".into()).await);
                        assert_eq!((motion.p_x, motion.p_y), (0.0, 0.0));
                    }
                    _ => unreachable!(),
                }
                Ok(Some(step + 1))
            },
            frame: rustv_std::block_on(rv_frame(32, 32)).unwrap(),
            number: 0,
            text_input: false,
            audio: false,
            keys: 0,
            buttons: 0,
            voices: Vec::new(),
            failure: None,
        };
        let mut first = device();
        hold(&mut first, GamepadButton::South);
        hold(&mut first, GamepadButton::DpadUp);
        first.set_key_down(Key::A, true);
        first.set_gamepad_axis(GamepadAxis::LeftX, 0.75);
        first.set_gamepad_axis(GamepadAxis::RightTrigger, 0.5);
        let mut second = device();
        second.set_gamepad_axis(GamepadAxis::LeftX, 0.75);
        second.set_gamepad_axis(GamepadAxis::RightX, 0.13);
        for input in [first, second, Input::default()] {
            app.update(&input, &mut audio, &mut controls, 0.016);
        }
        assert_eq!(app.state, Some(3));
        assert_eq!(app.failure, None);
    }
}
