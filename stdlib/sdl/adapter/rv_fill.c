// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "rustv_sdl.h"

// The rectangle adapter also checks this layout for SDL_GetSpanEnclosingRect.
SDL_COMPILE_TIME_ASSERT(rv_fill_rect, sizeof(SDL_Rect) == 16 && offsetof(SDL_Rect, x) == 0 &&
                        offsetof(SDL_Rect, y) == 4 && offsetof(SDL_Rect, w) == 8 && offsetof(SDL_Rect, h) == 12);

bool SDLCALL SDL_FillSurfaceRect(SDL_Surface *dst, const SDL_Rect *rect, Uint32 color)
{
    CHECK_PARAM(!SDL_SurfaceValid(dst)) {
        return SDL_InvalidParamError("SDL_FillSurfaceRect(): dst");
    }
    if (!rect) {
        rect = &dst->clip_rect;
        if (SDL_RectEmpty(rect)) {
            return true;
        }
    }
    return SDL_FillSurfaceRects(dst, rect, 1, color);
}

bool SDLCALL SDL_FillSurfaceRects(SDL_Surface *dst, const SDL_Rect *rects, int count, Uint32 color)
{
    CHECK_PARAM(!SDL_SurfaceValid(dst)) {
        return SDL_InvalidParamError("SDL_FillSurfaceRects(): dst");
    }
    CHECK_PARAM(!rects) {
        return SDL_InvalidParamError("SDL_FillSurfaceRects(): rects");
    }
    if (!dst->pixels && SDL_MUSTLOCK(dst)) {
        return SDL_SetError("SDL_FillSurfaceRects(): You must lock the surface");
    }
    if (!dst->pixels || !dst->w || !dst->h) {
        return true;
    }
    const int bits = SDL_BITSPERPIXEL(dst->format);
    const int bytes = SDL_BYTESPERPIXEL(dst->format);
    const RustV_Buffer pixels = { (Uint8 *)dst->pixels, (Uint64)dst->h * dst->pitch };
    if (bits < 8) {
        if (bits == 4 && count == 1 && !rects->x && !rects->y &&
            rects->w == dst->w && rects->h == dst->h) {
            return rv_sdl_fill_4bit(pixels, color);
        }
        return SDL_SetError("SDL_FillSurfaceRects(): Unsupported surface format");
    }
    if (bytes < 1 || bytes > 4) {
        return SDL_SetError("Unsupported pixel format");
    }
    const SDL_Rect c = dst->clip_rect;
    // SDL's rotation surface hides its guard rows by shortening h after
    // allocation, leaving a taller clip. Only expose the visible storage.
    const rv_SdlRect requested = { c.x, c.y, c.w, c.h };
    const rv_SdlRect visible = { 0, 0, dst->w, dst->h };
    // Even an empty clip must validate all input rectangles for overflow.
    const rv_SdlRect clip = rv_sdl_rect_intersection(requested, visible).p_value;
    const RustV_View boxes = { (const Uint8 *)rects, count > 0 ? (Uint64)count * sizeof(*rects) : 0 };
    switch (rv_sdl_fill_rects(pixels, dst->pitch, bytes, color, clip, boxes)) {
    case 0:
        return true;
    case 1:
        SDL_SetError("Potential rect math overflow");
        return true;
    default:
        return SDL_SetError("Invalid surface storage");
    }
}
