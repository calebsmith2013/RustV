// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "rustv_sdl.h"

static rv_SdlContact RV_touch_owner SDL_GUARDED_BY(SDL_touch_lock);

static bool RV_TouchMouse(Uint64 timestamp, SDL_TouchID id, SDL_FingerID fingerid, SDL_Window *window,
                          rv_SdlPoint2 point, bool down, bool motion) SDL_REQUIRES(SDL_touch_lock)
{
    SDL_Mouse *mouse = SDL_GetMouse();
    bool mouse_events = mouse->touch_mouse_events;
#ifdef SDL_PLATFORM_VITA
    if (!motion && mouse->vita_touch_mouse_device != id && mouse->vita_touch_mouse_device != 3) {
        mouse_events = false;
    }
#endif
    const rv_SdlContact input = { id, fingerid, true };
    const rv_SdlTouchPolicy policy = { id == SDL_MOUSE_TOUCHID, id == SDL_PEN_TOUCHID,
        mouse->mouse_touch_events, mouse->pen_touch_events, mouse_events, window != NULL };
    const rv_SdlTouchPointer bridge = rv_sdl_touch_pointer(RV_touch_owner, input, policy, point,
        window ? window->w : 0, window ? window->h : 0, down, motion);
    if (bridge.p_move_pointer) {
        SDL_SendMouseMotion(timestamp, window, SDL_TOUCH_MOUSEID, false,
                            bridge.p_position.p_x, bridge.p_position.p_y);
    }
    if (bridge.p_press || bridge.p_release) {
        SDL_SendMouseButton(timestamp, window, SDL_TOUCH_MOUSEID, SDL_BUTTON_LEFT, bridge.p_press);
    }
    if (bridge.p_track) {
        // Mouse event watches may have sent other touches synchronously.
        RV_touch_owner = rv_sdl_touch_owner(RV_touch_owner, input, down);
    }
    return bridge.p_accept;
}

static void RV_DeliverTouch(Uint64 timestamp, SDL_TouchID id, SDL_FingerID fingerid, SDL_Window *window,
                            SDL_EventType type, float x, float y, float pressure) SDL_REQUIRES(SDL_touch_lock)
{
    SDL_Touch *touch = SDL_GetTouch(id);
    const bool down = type == SDL_EVENT_FINGER_DOWN;
    const bool motion = type == SDL_EVENT_FINGER_MOTION;
    const rv_SdlTouchSample sample = { { x, y }, pressure };
    if (!touch || !RV_TouchMouse(timestamp, id, fingerid, window, sample.p_position, down, motion)) {
        return;
    }

    SDL_Finger *finger = SDL_GetFinger(touch, fingerid);
    const rv_SdlTouchSample prior = { { finger ? finger->x : 0.0f, finger ? finger->y : 0.0f },
                                      finger ? finger->pressure : 0.0f };
    const rv_SdlFingerChange change = rv_sdl_touch_change(prior, sample, finger != NULL, down, motion);
    if (!change.p_send) {
        return;
    }
    if (change.p_cancel) {
        SDL_SendTouch(timestamp, id, fingerid, window, SDL_EVENT_FINGER_CANCELED, x, y, pressure);
    }
    if (change.p_begin) {
        if (motion) {
            SDL_SendTouch(timestamp, id, fingerid, window, SDL_EVENT_FINGER_DOWN, x, y, pressure);
            return;
        }
        if (!SDL_AddFinger(touch, fingerid, x, y, pressure)) {
            return;
        }
    } else if (motion) {
        finger->x = change.p_sample.p_position.p_x;
        finger->y = change.p_sample.p_position.p_y;
        finger->pressure = change.p_sample.p_pressure;
    }
    if (SDL_EventEnabled(type)) {
        SDL_Event event;
        event.type = type;
        event.common.timestamp = timestamp;
        event.tfinger.touchID = id;
        event.tfinger.fingerID = fingerid;
        event.tfinger.x = change.p_sample.p_position.p_x;
        event.tfinger.y = change.p_sample.p_position.p_y;
        event.tfinger.dx = change.p_delta.p_x;
        event.tfinger.dy = change.p_delta.p_y;
        event.tfinger.pressure = change.p_sample.p_pressure;
        event.tfinger.windowID = window ? SDL_GetWindowID(window) : 0;
        SDL_PushEvent(&event);
    }
    if (!change.p_begin && !motion) {
        SDL_DelFinger(touch, fingerid);
    }
}

void SDL_SendTouch(Uint64 timestamp, SDL_TouchID id, SDL_FingerID fingerid, SDL_Window *window,
                   SDL_EventType type, float x, float y, float pressure)
{
    SDL_LockTouch();
    RV_DeliverTouch(timestamp, id, fingerid, window, type, x, y, pressure);
    SDL_UnlockTouch();
}

void SDL_SendTouchMotion(Uint64 timestamp, SDL_TouchID id, SDL_FingerID fingerid, SDL_Window *window,
                         float x, float y, float pressure)
{
    SDL_SendTouch(timestamp, id, fingerid, window, SDL_EVENT_FINGER_MOTION, x, y, pressure);
}
