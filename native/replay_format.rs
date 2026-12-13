// SPDX-License-Identifier: GPL-3.0-only
//! Portable Lantern input. Both the native game loop and the browser worker
//! check this schema. A row specifies a complete input state for one or more
//! ticks. One-shot input belongs to the first tick in the row.
use serde::{Deserialize, Serialize};

pub const BYTE_LIMIT: usize = 2 * 1024 * 1024;
pub const TICK_LIMIT: u64 = 36000;

pub const BUTTONS: [&str; 32] = [
    "South",
    "East",
    "West",
    "North",
    "Back",
    "Guide",
    "Start",
    "LeftStick",
    "RightStick",
    "LeftShoulder",
    "RightShoulder",
    "DpadUp",
    "DpadDown",
    "DpadLeft",
    "DpadRight",
    "Misc1",
    "RightPaddle1",
    "LeftPaddle1",
    "RightPaddle2",
    "LeftPaddle2",
    "Touchpad",
    "Misc2",
    "Misc3",
    "Misc4",
    "Misc5",
    "Misc6",
    "LeftTrigger",
    "RightTrigger",
    "LeftStickUp",
    "LeftStickDown",
    "LeftStickLeft",
    "LeftStickRight",
];
pub const KEY_NAMES: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "Left",
    "Right",
    "Up",
    "Down",
    "Escape",
    "Space",
    "Return",
    "Backspace",
    "Tab",
    "LeftCtrl",
    "LeftShift",
    "LeftAlt",
    "LeftGui",
    "RightCtrl",
    "RightShift",
    "RightAlt",
    "RightGui",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Minus",
    "Equals",
    "Period",
    "Slash",
    "LeftBracket",
    "RightBracket",
    "Backslash",
    "Semicolon",
    "Apostrophe",
    "Comma",
    "F11",
    "Num0",
    "Num1",
    "Num2",
    "Num3",
    "Num4",
    "Num5",
    "Num6",
    "Num7",
    "Num8",
    "Num9",
    "F6",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tape {
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u64>,
    #[serde(deserialize_with = "read_frames")]
    pub frames: Vec<Step>,
}

fn read_frames<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<Step>, D::Error> {
    struct Entries;
    impl<'de> serde::de::Visitor<'de> for Entries {
        type Value = Vec<Step>;
        fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
            out.write_str("a list of Lantern inputs")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut items: A,
        ) -> Result<Self::Value, A::Error> {
            let mut steps = Vec::new();
            while let Some(step) = items.next_element()? {
                if steps.len() == TICK_LIMIT as usize {
                    return Err(serde::de::Error::custom("too many replay entries"));
                }
                steps.push(step);
            }
            Ok(steps)
        }
    }
    input.deserialize_seq(Entries)
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pad {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub axes: Vec<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pressed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub released: Vec<String>,
}

fn blank<T: PartialEq + Default>(value: &T) -> bool {
    *value == T::default()
}

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Touch,
    Pen,
}

/// The primary mouse is already present on Step. Each non-mouse contact
/// appears for every tick of its lifetime, including a final release sample.
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Contact {
    pub id: u32,
    pub kind: Source,
    pub x: f32,
    pub y: f32,
    #[serde(skip_serializing_if = "blank")]
    pub dx: f32,
    #[serde(skip_serializing_if = "blank")]
    pub dy: f32,
    #[serde(skip_serializing_if = "blank")]
    pub pressure: f32,
    #[serde(skip_serializing_if = "blank")]
    pub tilt_x: f32,
    #[serde(skip_serializing_if = "blank")]
    pub tilt_y: f32,
    #[serde(skip_serializing_if = "blank")]
    pub eraser: bool,
    #[serde(skip_serializing_if = "blank")]
    pub barrel: bool,
    #[serde(skip_serializing_if = "blank")]
    pub pressed: bool,
    #[serde(skip_serializing_if = "blank")]
    pub released: bool,
    #[serde(skip_serializing_if = "blank")]
    pub canceled: bool,
}

impl Contact {
    pub fn held(&self) -> Option<Self> {
        (!self.released).then_some(Self {
            pressed: false,
            dx: 0.0,
            dy: 0.0,
            ..*self
        })
    }

    fn check(&self) -> Result<(), String> {
        if ![self.x, self.y, self.dx, self.dy]
            .iter()
            .all(|n| n.is_finite())
        {
            return Err("contact coordinates must be finite".into());
        }
        if !(0.0..=1.0).contains(&self.pressure) {
            return Err("contact pressure must be between 0 and 1".into());
        }
        if !(-90.0..=90.0).contains(&self.tilt_x) || !(-90.0..=90.0).contains(&self.tilt_y) {
            return Err("pen tilt must be between -90 and 90 degrees".into());
        }
        if self.kind != Source::Pen
            && (self.eraser || self.barrel || self.tilt_x != 0.0 || self.tilt_y != 0.0)
        {
            return Err("tilt, eraser and barrel require a pen".into());
        }
        if self.canceled && !self.released {
            return Err("a canceled contact must be released".into());
        }
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Step {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticks: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dt: Option<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub repeated: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pressed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub released: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "blank")]
    pub x: f32,
    #[serde(skip_serializing_if = "blank")]
    pub y: f32,
    #[serde(skip_serializing_if = "blank")]
    pub dx: f32,
    #[serde(skip_serializing_if = "blank")]
    pub dy: f32,
    #[serde(skip_serializing_if = "blank")]
    pub wheel: f32,
    #[serde(skip_serializing_if = "blank")]
    pub left: bool,
    #[serde(skip_serializing_if = "blank")]
    pub right: bool,
    #[serde(skip_serializing_if = "blank")]
    pub left_pressed: bool,
    #[serde(skip_serializing_if = "blank")]
    pub right_pressed: bool,
    #[serde(skip_serializing_if = "blank")]
    pub left_released: bool,
    #[serde(skip_serializing_if = "blank")]
    pub right_released: bool,
    #[serde(skip_serializing_if = "blank")]
    pub clicked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clicked_at: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focused: Option<bool>,
    #[serde(skip_serializing_if = "blank")]
    pub focus_lost: bool,
    #[serde(skip_serializing_if = "blank")]
    pub focus_gained: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<Contact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pad: Option<Pad>,
}

fn names<const N: usize>(available: &[&str], groups: [&[String]; N]) -> Result<(), String> {
    for group in groups {
        if group.len() > available.len() {
            return Err("too many button names".into());
        }
        let mut mask = 0u128;
        for name in group {
            let i = available
                .iter()
                .position(|&s| s == name)
                .ok_or_else(|| format!("unknown key or button {name:?}"))?;
            if mask & (1 << i) != 0 {
                return Err(format!("duplicate key or button {name:?}"));
            }
            mask |= 1 << i;
        }
    }
    Ok(())
}

impl Step {
    pub fn check(&self) -> Result<(), String> {
        if self.ticks == Some(0) {
            return Err("ticks must be positive".into());
        }
        if self.dt.is_some_and(|t| !(0.0..=60.0).contains(&t)) {
            return Err("dt must be between 0 and 60 seconds".into());
        }
        if self.text.len() > 4096 {
            return Err("text exceeds 4096 bytes".into());
        }
        if [self.x, self.y, self.dx, self.dy, self.wheel]
            .iter()
            .any(|n| !n.is_finite())
        {
            return Err("pointer values must be finite".into());
        }
        if let Some([x, y]) = self.clicked_at {
            if !self.clicked || !x.is_finite() || !y.is_finite() {
                return Err("clickedAt needs a click and two finite coordinates".into());
            }
        }
        names(KEY_NAMES, [&self.keys, &self.pressed, &self.repeated, &self.released])?;
        if self.contacts.len() > 16 {
            return Err("at most 16 contacts can share a frame".into());
        }
        for (i, contact) in self.contacts.iter().enumerate() {
            if contact.id == 0 || self.contacts[..i].iter().any(|c| c.id == contact.id) {
                return Err("contact IDs must be positive and unique in each frame".into());
            }
            contact.check()?;
        }
        if let Some(pad) = &self.pad {
            if pad.axes.len() > 6
                || pad.axes.iter().enumerate().any(|(i, &n)| {
                    let min = if i < 4 { -1.0 } else { 0.0 };
                    !(min..=1.0).contains(&n)
                })
            {
                return Err(
                    "expected up to four stick axes in -1..1 and two triggers in 0..1".into(),
                );
            }
            names(&BUTTONS, [&pad.buttons, &pad.pressed, &pad.released])?;
        }
        Ok(())
    }
}

impl Tape {
    pub fn read(source: &[u8], width: u64, height: u64) -> Result<(Self, u64), String> {
        if source.len() > BYTE_LIMIT {
            return Err("replay exceeds 2 MiB".into());
        }
        let tape: Tape =
            serde_json::from_slice(source).map_err(|e| format!("invalid Lantern replay. {e}"))?;
        if tape.version != 1 {
            return Err("expected Lantern replay version 1".into());
        }
        if tape.width.is_some_and(|w| w != width) || tape.height.is_some_and(|h| h != height) {
            return Err(format!(
                "replay dimensions do not match the {width} × {height} window"
            ));
        }
        if tape.frames.is_empty() {
            return Err("replay needs at least one frame".into());
        }
        let mut ticks = 0;
        for (i, step) in tape.frames.iter().enumerate() {
            step.check()
                .map_err(|e| format!("replay entry {}. {e}", i + 1))?;
            ticks = u64::saturating_add(ticks, step.ticks.unwrap_or(1));
            if ticks > TICK_LIMIT {
                return Err(format!("replay exceeds {TICK_LIMIT} ticks"));
            }
        }
        Ok((tape, ticks))
    }
}
