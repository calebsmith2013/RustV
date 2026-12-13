// SPDX-License-Identifier: GPL-3.0-only
//! Feed the installed SDL queue, then check the game callback and replay.
//! Run in its own process. SDL and lantern.run both expect the main thread.
use rustv_visual::{rv_Frame, rv_Input, rv_contacts, rv_gesture, rv_run, rv_window};
use sdl3_sys::{events::*, pen::*, stdinc::SDL_free, touch::*, video::*};

fn window() -> (SDL_WindowID, f32, f32) {
    // SAFETY: the game owns one live SDL window for the entire callback.
    unsafe {
        let mut n = 0;
        let windows = SDL_GetWindows(&mut n);
        assert!(!windows.is_null() && n == 1);
        let win = *windows;
        SDL_free(windows.cast());
        let (mut w, mut h) = (0, 0);
        assert!(SDL_GetWindowSize(win, &mut w, &mut h));
        assert!(w > 160 && h > 90);
        (SDL_GetWindowID(win), w as f32, h as f32)
    }
}

fn push(mut e: SDL_Event) {
    // SAFETY: all event constructors below match their tagged union field
    // and SDL_PushEvent copies the event before this stack frame goes away.
    assert!(unsafe { SDL_PushEvent(&mut e) });
}

fn focus(id: SDL_WindowID, kind: SDL_EventType) {
    push(SDL_Event {
        window: SDL_WindowEvent {
            r#type: kind,
            windowID: id,
            ..Default::default()
        },
    });
}

fn touch(which: SDL_WindowID, kind: SDL_EventType, device: SDL_TouchID, x: f32, y: f32) {
    push(SDL_Event {
        tfinger: SDL_TouchFingerEvent {
            r#type: kind,
            windowID: which,
            touchID: device,
            fingerID: SDL_FingerID(123456789),
            x,
            y,
            pressure: 0.625,
            ..Default::default()
        },
    });
}

async fn update(_: rv_Frame, event: rv_Input, replay: bool) -> Result<Option<bool>, String> {
    let points = rv_contacts(event.clone()).await;
    let gesture = rv_gesture(event.clone()).await;
    let (win, w, h) = window();
    let pen = SDL_PenID(40001);
    let state = SDL_PenInputFlags(
        SDL_PEN_INPUT_DOWN.0 | SDL_PEN_INPUT_ERASER_TIP.0 | SDL_PEN_INPUT_BUTTON_1.0,
    );
    let expected = match event.p_frame {
        7 => (false, true, false),
        8 => (false, false, false),
        9 => (true, false, true),
        10 => (true, true, true),
        _ => (true, false, false),
    };
    assert_eq!(
        (event.p_focused, event.p_focus_lost, event.p_focus_gained),
        expected,
        "focus at frame {}",
        event.p_frame
    );
    match event.p_frame {
        0 => {
            assert_eq!(points.len(), 0);
            if !replay {
                for device in [SDL_MOUSE_TOUCHID, SDL_PEN_TOUCHID] {
                    touch(win, SDL_EVENT_FINGER_DOWN, device, 0.0, 0.0);
                }
                touch(
                    SDL_WindowID(100004),
                    SDL_EVENT_FINGER_DOWN,
                    SDL_TouchID(1),
                    0.0,
                    0.0,
                );
                touch(win, SDL_EVENT_FINGER_DOWN, SDL_TouchID(99), 0.25, 0.5);
                touch(win, SDL_EVENT_FINGER_DOWN, SDL_TouchID(77), 0.75, 0.5);
            }
        }
        1 => {
            assert_eq!(points.len(), 2);
            let a = points.element(0);
            let b = points.element(1);
            assert_eq!((a.p_id, b.p_id), (1, 2));
            assert!(a.p_pressed && b.p_pressed && a.p_down && a.p_kind == "touch");
            assert_eq!(
                (a.p_x, b.p_x, a.p_y, a.p_pressure),
                (40.0, 120.0, 45.0, 0.625)
            );
            assert_eq!(
                (gesture.p_count, gesture.p_x, gesture.p_zoom),
                (2, 80.0, 1.0)
            );
            if !replay {
                touch(win, SDL_EVENT_FINGER_MOTION, SDL_TouchID(77), 0.825, 0.5);
                touch(win, SDL_EVENT_FINGER_MOTION, SDL_TouchID(77), 0.875, 0.5);
                touch(win, SDL_EVENT_FINGER_MOTION, SDL_TouchID(99), 0.125, 0.5);
            }
        }
        2 => {
            assert!(!points.element(1).p_pressed);
            assert_eq!(
                (points.element(0).p_dx, points.element(1).p_dx),
                (-20.0, 20.0)
            );
            assert_eq!(
                (gesture.p_dx, gesture.p_zoom, gesture.p_rotation),
                (0.0, 1.5, 0.0)
            );
            if !replay {
                touch(win, SDL_EVENT_FINGER_UP, SDL_TouchID(99), 0.125, 0.5);
                touch(win, SDL_EVENT_FINGER_CANCELED, SDL_TouchID(77), 0.875, 0.5);
                for (axis, value) in [
                    (SDL_PEN_AXIS_PRESSURE, 0.75),
                    (SDL_PEN_AXIS_XTILT, -35.0),
                    (SDL_PEN_AXIS_YTILT, 18.0),
                ] {
                    push(SDL_Event {
                        paxis: SDL_PenAxisEvent {
                            r#type: SDL_EVENT_PEN_AXIS,
                            windowID: win,
                            which: pen,
                            x: w / 4.0,
                            y: h / 4.0,
                            axis,
                            value,
                            ..Default::default()
                        },
                    });
                }
                push(SDL_Event {
                    ptouch: SDL_PenTouchEvent {
                        r#type: SDL_EVENT_PEN_DOWN,
                        windowID: win,
                        which: pen,
                        pen_state: state,
                        x: w / 4.0,
                        y: h / 4.0,
                        eraser: true,
                        down: true,
                        ..Default::default()
                    },
                });
            }
        }
        3 => {
            assert_eq!(points.len(), 3);
            assert!(points.element(0).p_released && !points.element(0).p_canceled);
            assert!(points.element(1).p_canceled && !points.element(1).p_down);
            let p = points.element(2);
            assert_eq!((p.p_x, p.p_y, p.p_id), (40.0, 22.5, 3));
            assert_eq!((p.p_pressure, p.p_tilt_x, p.p_tilt_y), (0.75, -35.0, 18.0));
            assert!(p.p_kind == "pen" && p.p_eraser && p.p_barrel && p.p_pressed);
            if !replay {
                push(SDL_Event {
                    pmotion: SDL_PenMotionEvent {
                        r#type: SDL_EVENT_PEN_MOTION,
                        windowID: win,
                        which: pen,
                        pen_state: state,
                        x: w / 2.0,
                        y: h / 2.0,
                        ..Default::default()
                    },
                });
            }
        }
        4 => {
            assert_eq!(points.len(), 1);
            assert_eq!((gesture.p_dx, gesture.p_dy), (40.0, 22.5));
            assert!(!points.element(0).p_pressed);
            if !replay {
                push(SDL_Event {
                    pproximity: SDL_PenProximityEvent {
                        r#type: SDL_EVENT_PEN_PROXIMITY_OUT,
                        windowID: win,
                        which: pen,
                        ..Default::default()
                    },
                });
                touch(win, SDL_EVENT_FINGER_DOWN, SDL_TouchID(77), 0.75, 0.25);
                touch(win, SDL_EVENT_FINGER_UP, SDL_TouchID(77), 0.75, 0.25);
            }
        }
        5 => {
            assert!(points.element(0).p_canceled && points.element(0).p_released);
            let tap = points.element(1);
            assert!(tap.p_pressed && tap.p_released && !tap.p_down);
            if !replay {
                focus(SDL_WindowID(100004), SDL_EVENT_WINDOW_FOCUS_LOST);
                for i in 1..=35 {
                    touch(win, SDL_EVENT_FINGER_DOWN, SDL_TouchID(i), 0.5, 0.5);
                }
            }
        }
        6 => {
            assert_eq!(gesture.p_count, 16);
            assert_eq!((gesture.p_zoom, gesture.p_rotation), (1.0, 0.0));
            if !replay {
                focus(win, SDL_EVENT_WINDOW_FOCUS_LOST);
            }
        }
        7 => {
            assert_eq!(points.len(), 16);
            for i in 0..16 {
                assert!(points.element(i).p_canceled);
            }
            if !replay {
                focus(SDL_WindowID(100004), SDL_EVENT_WINDOW_FOCUS_GAINED);
                focus(win, SDL_EVENT_WINDOW_FOCUS_LOST);
            }
        }
        8 => {
            assert_eq!(points.len(), 0);
            if !replay {
                focus(win, SDL_EVENT_WINDOW_FOCUS_GAINED);
            }
        }
        9 => {
            if !replay {
                focus(win, SDL_EVENT_WINDOW_FOCUS_LOST);
                focus(win, SDL_EVENT_WINDOW_FOCUS_GAINED);
            }
        }
        10 => {}
        11 => return Ok(None),
        _ => panic!("unexpected frame"),
    }
    Ok(Some(replay))
}

fn main() {
    rustv_std::block_on(async {
        let mut config = rv_window("Contact test".into(), 160, 90).await;
        config.p_scale = 3;
        let play = std::env::var_os("RUSTV_LANTERN_REPLAY").is_some();
        rv_run(config, play, update).await.unwrap();
        println!("Lantern contact checks passed (replay={play})");
    });
}
