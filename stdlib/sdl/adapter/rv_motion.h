// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


    const float gain = relative ? RV_PointerGain(mouse, timestamp, window, mouseID, &x, &y) : 1.0f;
    const bool clip = window && !(window->flags & SDL_WINDOW_MOUSE_CAPTURE);
    const bool first_touch = mouseID == SDL_TOUCH_MOUSEID && !SDL_GetMouseButtonState(mouse, mouseID, true);
    const rv_SdlPoint2 motion = { x, y };
    const rv_SdlRect empty = { 0, 0, 0, 0 };
    const rv_SdlPointerState state = {
        { mouse->x, mouse->y }, { mouse->last_x, mouse->last_y },
        { mouse->x_accu, mouse->y_accu },
        { mouse->integer_mode_residual_motion_x, mouse->integer_mode_residual_motion_y },
        mouse->click_motion_x, mouse->click_motion_y, mouse->has_position
    };
    const rv_SdlPointerEvent change = rv_sdl_pointer_motion(state, motion, gain, relative,
        (mouse->integer_mode_flags & 1) != 0, first_touch, clip, clip ? RV_PointerBounds(window) : empty);
    const rv_SdlPointerState next = change.p_state;
    mouse->integer_mode_residual_motion_x = next.p_residual.p_x;
    mouse->integer_mode_residual_motion_y = next.p_residual.p_y;
    if (!change.p_send) {
        return;
    }
    xrel = change.p_delta.p_x;
    yrel = change.p_delta.p_y;
    mouse->x_accu = next.p_accumulated.p_x;
    mouse->y_accu = next.p_accumulated.p_y;
    mouse->x = next.p_position.p_x;
    mouse->y = next.p_position.p_y;
    mouse->has_position = next.p_known;
    mouse->last_x = next.p_last.p_x;
    mouse->last_y = next.p_last.p_y;
    mouse->click_motion_x = next.p_travel_x;
    mouse->click_motion_y = next.p_travel_y;
