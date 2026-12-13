// SPDX-License-Identifier: GPL-3.0-only
//! Linux-only extension compiled into the staged engine by build_lantern.py.
//! Observe the events the game actually polled, after logical presentation.
//! An SDL event watch would run before conversion, sometimes on another thread.
use sdl3_sys::{
    events::*,
    pen::*,
    touch::SDL_MOUSE_TOUCHID,
    video::{SDL_GetWindowID, SDL_Window, SDL_WindowID},
};
use std::cell::RefCell;

// Do not expose hardware or operating system identifiers in saved input.
const MAX: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub id: u32,
    pub pen: bool,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub pressure: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    pub eraser: bool,
    pub barrel: bool,
    pub pressed: bool,
    pub released: bool,
    pub canceled: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Device {
    Pen(SDL_PenID),
    Finger(u64, u64),
}

#[derive(Default)]
struct Stream {
    serial: u32,
    unfocused: bool,
    lost_focus: bool,
    gained_focus: bool,
    active: Vec<(Device, Sample)>,
    // Some tablets report pressure and tilt before the tip touches.
    axes: Vec<(SDL_PenID, [f32; 3])>,
}

impl Stream {
    fn point(&mut self, device: Device) -> Option<&mut Sample> {
        self.active
            .iter_mut()
            .rev()
            .find(|(key, s)| *key == device && !s.released)
            .map(|(_, s)| s)
    }

    fn begin(&mut self, device: Device, x: f32, y: f32) {
        if let Some(old) = self.point(device) {
            old.canceled = true;
            old.released = true;
        }
        if self.active.len() >= MAX {
            return;
        }
        loop {
            self.serial = self.serial.wrapping_add(1).max(1);
            if !self.active.iter().any(|(_, s)| s.id == self.serial) {
                break;
            }
        }
        self.active.push((
            device,
            Sample {
                id: self.serial,
                pen: matches!(device, Device::Pen(_)),
                pressed: true,
                x,
                y,
                ..Sample::default()
            },
        ));
    }

    fn cancel(&mut self, device: Option<Device>) {
        for (key, sample) in &mut self.active {
            if !sample.released && device.is_none_or(|d| d == *key) {
                sample.canceled = true;
                sample.released = true;
                sample.pressure = 0.0;
            }
        }
    }

    fn read(&mut self) -> Vec<Sample> {
        let result = self.active.iter().map(|(_, s)| *s).collect();
        self.active.retain_mut(|(_, sample)| {
            sample.pressed = false;
            sample.dx = 0.0;
            sample.dy = 0.0;
            !sample.released
        });
        result
    }

    fn pen(
        &mut self,
        which: SDL_PenID,
        x: f32,
        y: f32,
        state: SDL_PenInputFlags,
        axis: Option<(SDL_PenAxis, f32)>,
        kind: SDL_EventType,
    ) {
        let id = Device::Pen(which);
        if kind == SDL_EVENT_PEN_DOWN {
            self.begin(id, x, y);
        }
        let slot = self.axes.iter().position(|(pen, _)| *pen == which);
        let mut axes = slot.map(|i| self.axes[i].1).unwrap_or_default();
        if let Some((axis, value)) = axis {
            if !value.is_finite() {
                return;
            }
            match axis {
                SDL_PEN_AXIS_PRESSURE => axes[0] = value.clamp(0.0, 1.0),
                SDL_PEN_AXIS_XTILT => axes[1] = value.clamp(-90.0, 90.0),
                SDL_PEN_AXIS_YTILT => axes[2] = value.clamp(-90.0, 90.0),
                _ => return,
            }
            if let Some(i) = slot {
                self.axes.remove(i);
            }
            if self.axes.len() == MAX {
                self.axes.remove(0);
            }
            self.axes.push((which, axes));
        }
        if let Some(s) = self.point(id) {
            s.move_to(x, y);
            [s.pressure, s.tilt_x, s.tilt_y] = axes;
            s.eraser = state.0 & SDL_PEN_INPUT_ERASER_TIP.0 != 0;
            s.barrel = state.0 & SDL_PEN_INPUT_BUTTON_1.0 != 0;
            s.released = kind == SDL_EVENT_PEN_UP;
        }
    }

    // SAFETY: a polled SDL event's type determines its initialized union member.
    // No pointers or borrowed event data escape this call.
    unsafe fn event(&mut self, event: &SDL_Event, kind: SDL_EventType, window: SDL_WindowID) {
        match kind {
            SDL_EVENT_FINGER_DOWN
            | SDL_EVENT_FINGER_UP
            | SDL_EVENT_FINGER_CANCELED
            | SDL_EVENT_FINGER_MOTION => {
                let e = unsafe { event.tfinger };
                if e.windowID != window || matches!(e.touchID, SDL_MOUSE_TOUCHID | SDL_PEN_TOUCHID)
                {
                    return;
                }
                let device = Device::Finger(e.touchID.0, e.fingerID.0);
                if kind == SDL_EVENT_FINGER_DOWN {
                    self.begin(device, e.x, e.y);
                }
                if let Some(s) = self.point(device) {
                    s.move_to(e.x, e.y);
                    s.pressure = e.pressure.clamp(0.0, 1.0);
                    s.canceled = kind == SDL_EVENT_FINGER_CANCELED;
                    s.released = s.canceled || kind == SDL_EVENT_FINGER_UP;
                }
            }
            SDL_EVENT_PEN_DOWN | SDL_EVENT_PEN_UP => {
                let e = unsafe { event.ptouch };
                if e.windowID == window {
                    self.pen(e.which, e.x, e.y, e.pen_state, None, kind);
                    if let Some((_, s)) = self
                        .active
                        .iter_mut()
                        .rev()
                        .find(|(d, _)| *d == Device::Pen(e.which))
                    {
                        s.eraser = e.eraser;
                    }
                }
            }
            SDL_EVENT_PEN_MOTION => {
                let e = unsafe { event.pmotion };
                if e.windowID == window {
                    self.pen(e.which, e.x, e.y, e.pen_state, None, kind);
                }
            }
            SDL_EVENT_PEN_BUTTON_DOWN | SDL_EVENT_PEN_BUTTON_UP => {
                let e = unsafe { event.pbutton };
                if e.windowID == window {
                    self.pen(e.which, e.x, e.y, e.pen_state, None, kind);
                }
            }
            SDL_EVENT_PEN_AXIS => {
                let e = unsafe { event.paxis };
                if e.windowID == window {
                    self.pen(
                        e.which,
                        e.x,
                        e.y,
                        e.pen_state,
                        Some((e.axis, e.value)),
                        kind,
                    );
                }
            }
            SDL_EVENT_PEN_PROXIMITY_OUT => {
                let e = unsafe { event.pproximity };
                if e.windowID == window || e.windowID.0 == 0 {
                    self.cancel(Some(Device::Pen(e.which)));
                    self.axes.retain(|(pen, _)| *pen != e.which);
                }
            }
            SDL_EVENT_WINDOW_FOCUS_LOST if unsafe { event.window.windowID } == window => {
                self.lost_focus |= !self.unfocused;
                self.unfocused = true;
                self.cancel(None);
                self.axes.clear();
            }
            SDL_EVENT_WINDOW_FOCUS_GAINED if unsafe { event.window.windowID } == window => {
                self.gained_focus |= self.unfocused;
                self.unfocused = false;
            }
            _ => {}
        }
    }
}

impl Sample {
    fn move_to(&mut self, x: f32, y: f32) {
        self.dx += x - self.x;
        self.dy += y - self.y;
        self.x = x;
        self.y = y;
    }
}

thread_local! {
    static CONTACTS: RefCell<Stream> = RefCell::new(Stream::default());
}

/// Start each new window with an empty contact history.
pub fn reset() {
    CONTACTS.with_borrow_mut(|s| *s = Stream::default());
}

pub fn read() -> Vec<Sample> {
    CONTACTS.with_borrow_mut(Stream::read)
}

/// Retain both transitions when focus leaves and returns between updates.
/// A headless window starts focused until SDL reports otherwise.
pub fn read_focus() -> (bool, bool, bool) {
    CONTACTS.with_borrow_mut(|s| {
        (
            !s.unfocused,
            std::mem::take(&mut s.lost_focus),
            std::mem::take(&mut s.gained_focus),
        )
    })
}

/// Called exclusively inside the staged engine's SDL_PollEvent loop.
/// SAFETY: window belongs to this loop and event is a valid SDL event.
pub(crate) unsafe fn capture(window: *mut SDL_Window, event: &SDL_Event) {
    let kind = SDL_EventType(unsafe { event.r#type });
    if matches!(
        kind,
        SDL_EVENT_FINGER_DOWN
            | SDL_EVENT_FINGER_UP
            | SDL_EVENT_FINGER_MOTION
            | SDL_EVENT_FINGER_CANCELED
            | SDL_EVENT_PEN_DOWN
            | SDL_EVENT_PEN_UP
            | SDL_EVENT_PEN_MOTION
            | SDL_EVENT_PEN_BUTTON_DOWN
            | SDL_EVENT_PEN_BUTTON_UP
            | SDL_EVENT_PEN_AXIS
            | SDL_EVENT_PEN_PROXIMITY_OUT
            | SDL_EVENT_WINDOW_FOCUS_LOST
            | SDL_EVENT_WINDOW_FOCUS_GAINED
    ) {
        let id = unsafe { SDL_GetWindowID(window) };
        if id.0 != 0 {
            CONTACTS.with_borrow_mut(|s| unsafe { s.event(event, kind, id) });
        }
    }
}
