// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


    if (clicks < 0) {
        SDL_MouseClickState *history = GetMouseClickState(source, button);
        if (down && history) {
            const Uint64 now = SDL_GetTicks();
            history->click_count = (Uint8)rv_sdl_pointer_clicks(now, history->last_timestamp,
                mouse->double_click_time, history->click_count, mouse->click_motion_x - history->click_motion_x,
                mouse->click_motion_y - history->click_motion_y, mouse->double_click_radius);
            history->last_timestamp = now;
            history->click_motion_x = mouse->click_motion_x;
            history->click_motion_y = mouse->click_motion_y;
        }
        clicks = history ? history->click_count : 1;
    }
