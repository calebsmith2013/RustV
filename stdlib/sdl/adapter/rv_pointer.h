// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "rustv_sdl.h"

bool SDL_MousePositionInWindow(SDL_Window *window, float x, float y)
{
    if (!window) {
        return false;
    }
    const rv_SdlPoint2 point = { x, y };
    const rv_SdlPoint2 size = { (float)window->w, (float)window->h };
    return rv_sdl_pointer_inside(point, size, (window->flags & SDL_WINDOW_MOUSE_CAPTURE) != 0);
}

static rv_SdlRect RV_PointerBounds(SDL_Window *window)
{
    SDL_Rect area = { 0, 0, window->w, window->h };
    const SDL_Rect *confine = SDL_GetWindowMouseRect(window);
    SDL_Rect limited;
    if (confine && SDL_GetRectIntersection(confine, &area, &limited)) {
        area = limited;
    }
    const rv_SdlRect bounds = { area.x, area.y, area.w, area.h };
    return bounds;
}

static float RV_PointerGain(SDL_Mouse *mouse, Uint64 timestamp, SDL_Window *window, SDL_MouseID id,
                            float *x, float *y)
{
    if (!mouse->relative_mode) {
        return mouse->enable_normal_speed_scale ? mouse->normal_speed_scale : 1.0f;
    }
    if (mouse->InputTransform) {
        mouse->InputTransform(mouse->input_transform_data, timestamp, window, id, x, y);
        return 1.0f;
    }
    if (mouse->enable_relative_system_scale && mouse->ApplySystemScale) {
        mouse->ApplySystemScale(mouse->system_scale_data, timestamp, window, id, x, y);
    }
    return mouse->enable_relative_speed_scale ? mouse->relative_speed_scale : 1.0f;
}
