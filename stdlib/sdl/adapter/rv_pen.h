// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "rustv_sdl.h"

// The meaning of each command is shared with pen.rv.
enum RV_PenKind { RV_TIP, RV_AXIS, RV_MOTION, RV_BUTTON, RV_PROXIMITY };
SDL_COMPILE_TIME_ASSERT(pen_axes, SDL_PEN_AXIS_COUNT == 7);
SDL_COMPILE_TIME_ASSERT(pen_flags, SDL_PEN_INPUT_DOWN == 1 && SDL_PEN_INPUT_ERASER_TIP == (1u << 30) &&
                        SDL_PEN_INPUT_IN_PROXIMITY == (1u << 31));

SDL_PenCapabilityFlags SDL_GetPenCapabilityFromAxis(SDL_PenAxis axis)
{
    return (SDL_PenCapabilityFlags)rv_sdl_pen_capability((Uint64)axis);
}

static void RV_PenBridge(Uint64 timestamp, SDL_PenID id, SDL_Window *window, rv_SdlPenCommand input,
                         rv_SdlPoint2 point, float pressure)
{
    SDL_Mouse *mouse = SDL_GetMouse();
    if (mouse && window) {
        const rv_SdlPoint2 size = { (float)window->w, (float)window->h };
        const rv_SdlPenRoute route = rv_sdl_pen_route(pen_touching, id, input, point, size,
                                                      mouse->pen_mouse_events, mouse->pen_touch_events);
        if (route.p_move_pointer) {
            SDL_SendMouseMotion(timestamp, window, SDL_PEN_MOUSEID, false, point.p_x, point.p_y);
        }
        if (route.p_mouse_button) {
            SDL_SendMouseButton(timestamp, window, SDL_PEN_MOUSEID, (Uint8)route.p_mouse_button, input.p_down);
        }
        if (route.p_touch) {
            const SDL_EventType type = input.p_down ? SDL_EVENT_FINGER_DOWN : SDL_EVENT_FINGER_UP;
            SDL_SendTouch(timestamp, SDL_PEN_TOUCHID, SDL_BUTTON_LEFT, window, type,
                          route.p_normalized.p_x, route.p_normalized.p_y, pressure);
        }
        if (route.p_touch_motion) {
            SDL_SendTouchMotion(timestamp, SDL_PEN_TOUCHID, SDL_BUTTON_LEFT, window,
                                route.p_normalized.p_x, route.p_normalized.p_y, pressure);
        }
    }
    if (input.p_kind == RV_TIP) {
        pen_touching = (SDL_PenID)rv_sdl_pen_owner(pen_touching, id, input.p_down);
    }
}

static void RV_PenInput(Uint64 timestamp, SDL_PenID id, SDL_Window *window,
                        SDL_EventType type, rv_SdlPenCommand input)
{
    // As in the upstream backend, the read lock protects the device array.
    // Copy all values needed for delivery before invoking event watches.
    SDL_LockRWLockForReading(pen_device_rwlock);
    SDL_Pen *pen = FindPenByInstanceId(id);
    if (!pen) {
        SDL_UnlockRWLock(pen_device_rwlock);
        return;
    }
    const rv_SdlPoint2 point = { pen->x, pen->y };
    const float value = input.p_kind == RV_AXIS ? pen->axes[input.p_index] : 0.0f;
    rv_SdlPenChange change = rv_sdl_pen_change(pen->input_state, point, value,
                                              pen->pending_proximity_out, input);
    if (change.p_enter) {
        SDL_SendPenProximity(timestamp, id, window, true, true);
        const rv_SdlPoint2 after = { pen->x, pen->y };
        change = rv_sdl_pen_change(pen->input_state, after, value, pen->pending_proximity_out, input);
    }
    pen->pending_proximity_out = change.p_pending;
    if (input.p_kind == RV_PROXIMITY && change.p_pending) {
        pen->pending_proximity_window_id = window ? window->id : 0;
        SDL_SetAtomicInt(&pending_proximity_out, true);
    }
    if (!change.p_send) {
        SDL_UnlockRWLock(pen_device_rwlock);
        return;
    }
    if (input.p_kind == RV_AXIS) {
        pen->axes[input.p_index] = change.p_value;
    } else if (input.p_kind == RV_MOTION) {
        pen->x = change.p_position.p_x;
        pen->y = change.p_position.p_y;
    } else {
        pen->input_state = (SDL_PenInputFlags)change.p_flags;
    }
    const float pressure = pen->axes[SDL_PEN_AXIS_PRESSURE];
    SDL_UnlockRWLock(pen_device_rwlock);

    const bool enabled = SDL_EventEnabled(type);
    if (enabled) {
        SDL_Event event;
        SDL_zero(event);
        event.type = type;
        event.common.timestamp = timestamp;
        const SDL_WindowID wid = window ? window->id : 0;
        switch (input.p_kind) {
        case RV_TIP:
            event.ptouch.windowID = wid;
            event.ptouch.which = id;
            event.ptouch.pen_state = (SDL_PenInputFlags)change.p_flags;
            event.ptouch.x = change.p_position.p_x;
            event.ptouch.y = change.p_position.p_y;
            event.ptouch.eraser = input.p_eraser;
            event.ptouch.down = input.p_down;
            break;
        case RV_AXIS:
            event.paxis.windowID = wid;
            event.paxis.which = id;
            event.paxis.pen_state = (SDL_PenInputFlags)change.p_flags;
            event.paxis.x = change.p_position.p_x;
            event.paxis.y = change.p_position.p_y;
            event.paxis.axis = (SDL_PenAxis)input.p_index;
            event.paxis.value = change.p_value;
            break;
        case RV_MOTION:
            event.pmotion.windowID = wid;
            event.pmotion.which = id;
            event.pmotion.pen_state = (SDL_PenInputFlags)change.p_flags;
            event.pmotion.x = change.p_position.p_x;
            event.pmotion.y = change.p_position.p_y;
            break;
        case RV_BUTTON:
            event.pbutton.windowID = wid;
            event.pbutton.which = id;
            event.pbutton.pen_state = (SDL_PenInputFlags)change.p_flags;
            event.pbutton.x = change.p_position.p_x;
            event.pbutton.y = change.p_position.p_y;
            event.pbutton.button = (Uint8)input.p_index;
            event.pbutton.down = input.p_down;
            break;
        case RV_PROXIMITY:
            event.pproximity.windowID = wid;
            event.pproximity.which = id;
            break;
        }
        SDL_PushEvent(&event);
    }
    // Tip changes still drive mouse and touch when tip delivery is disabled.
    if (input.p_kind == RV_TIP || (enabled && input.p_kind != RV_PROXIMITY)) {
        RV_PenBridge(timestamp, id, window, input, change.p_position, pressure);
    }
}

void SDL_SendPenTouch(Uint64 timestamp, SDL_PenID id, SDL_Window *window, bool eraser, bool down)
{
    const rv_SdlPenCommand input = { RV_TIP, 0, { 0, 0 }, 0, down, eraser, false };
    RV_PenInput(timestamp, id, window, down ? SDL_EVENT_PEN_DOWN : SDL_EVENT_PEN_UP, input);
}

void SDL_SendPenAxis(Uint64 timestamp, SDL_PenID id, SDL_Window *window, SDL_PenAxis axis, float value)
{
    SDL_assert(axis >= 0 && axis < SDL_PEN_AXIS_COUNT);
    if ((Uint32)axis >= SDL_PEN_AXIS_COUNT) {
        return;
    }
    const rv_SdlPenCommand input = { RV_AXIS, (Uint64)axis, { 0, 0 }, value, false, false, false };
    RV_PenInput(timestamp, id, window, SDL_EVENT_PEN_AXIS, input);
}

void SDL_SendPenMotion(Uint64 timestamp, SDL_PenID id, SDL_Window *window, float x, float y)
{
    const rv_SdlPenCommand input = { RV_MOTION, 0, { x, y }, 0, false, false, false };
    RV_PenInput(timestamp, id, window, SDL_EVENT_PEN_MOTION, input);
}

void SDL_SendPenButton(Uint64 timestamp, SDL_PenID id, SDL_Window *window, Uint8 button, bool down)
{
    const rv_SdlPenCommand input = { RV_BUTTON, button, { 0, 0 }, 0, down, false, false };
    RV_PenInput(timestamp, id, window, down ? SDL_EVENT_PEN_BUTTON_DOWN : SDL_EVENT_PEN_BUTTON_UP, input);
}

void SDL_SendPenProximity(Uint64 timestamp, SDL_PenID id, SDL_Window *window, bool in, bool immediate)
{
    const rv_SdlPenCommand input = { RV_PROXIMITY, 0, { 0, 0 }, 0, in, false, immediate };
    RV_PenInput(timestamp, id, window, in ? SDL_EVENT_PEN_PROXIMITY_IN : SDL_EVENT_PEN_PROXIMITY_OUT, input);
}
