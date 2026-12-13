// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

// Included once by the checked build-tree copy of SDL_render.c.
#include "rustv_sdl.h"

static SDL_Rect RustV_PixelRect(const SDL_RenderViewState *view, bool viewport)
{
    const SDL_Rect rect = viewport ? view->viewport : view->clip_rect;
    const rv_SdlFRect box = {(float)rect.x, (float)rect.y, (float)rect.w, (float)rect.h};
    const rv_SdlPoint2 scale = {view->current_scale.x, view->current_scale.y};
    const rv_SdlPoint2 offset = {viewport ? view->logical_offset.x : 0.0f, viewport ? view->logical_offset.y : 0.0f};
    const rv_SdlPoint2 extent = {(float)view->pixel_w, (float)view->pixel_h};
    const rv_SdlFRect r = rv_sdl_pixel_rect(box, scale, offset, extent, viewport);
    const SDL_Rect result = {(int)r.p_x, (int)r.p_y, (int)r.p_w, (int)r.p_h};
    return result;
}

static void UpdatePixelViewport(SDL_Renderer *renderer, SDL_RenderViewState *view)
{
    view->pixel_viewport = RustV_PixelRect(view, true);
}

static void UpdatePixelClipRect(SDL_Renderer *renderer, SDL_RenderViewState *view)
{
    view->pixel_clip_rect = RustV_PixelRect(view, false);
}
