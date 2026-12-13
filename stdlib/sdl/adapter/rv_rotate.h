// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

// Altered SDL_gfx rotation bridge. See ../LICENSE.rotate.txt.
#include "rustv_sdl.h"

void SDLgfx_rotozoomSurfaceSizeTrig(int width, int height, double angle, const SDL_FPoint *center,
                                   SDL_Rect *rect_dest, double *cangle, double *sangle)
{
    const rv_SdlPoint2 pivot = { center->x, center->y };
    const rv_SdlRotation rotation = rv_sdl_rotation(width, height, angle, pivot);
    const rv_SdlRect r = rotation.p_bounds;
    *cangle = rotation.p_cosine;
    *sangle = rotation.p_sine;
    rect_dest->x = (int)r.p_x;
    rect_dest->y = (int)r.p_y;
    rect_dest->w = (int)r.p_w;
    rect_dest->h = (int)r.p_h;
}

// SDL owns format selection, palette, blend state, locking and allocation.
// The source may refer to a subrectangle. Its final row ends after the last
// pixel, before any trailing bytes in the parent image.
static bool RustV_Rotate(SDL_Surface *src, SDL_Surface *dst, int bytes, int quadrant,
                         double cosine, double sine, const SDL_Rect *bounds, const SDL_FPoint *center,
                         bool flipx, bool flipy, bool smooth)
{
    if (dst->w == 0 || dst->h == 0) {
        return true;
    }
    if (!src->pixels || !dst->pixels || src->w <= 0 || dst->w <= 0 ||
        src->h <= 0 || dst->h <= 0 || src->pitch <= 0 || dst->pitch <= 0 ||
        src->w > src->pitch / bytes || dst->w > dst->pitch / bytes) {
        return SDL_SetError("Invalid rotation storage");
    }
    const rv_SdlPlane from = { src->w, src->h, src->pitch };
    const rv_SdlPlane to = { dst->w, dst->h, dst->pitch };
    const RustV_View input = { src->pixels, (Uint64)(src->h - 1) * src->pitch + (Uint64)src->w * bytes };
    const RustV_Buffer output = { dst->pixels, (Uint64)dst->pitch * dst->h };
    const rv_SdlRotation rotation = { { bounds->x, bounds->y, bounds->w, bounds->h }, cosine, sine, quadrant };
    const rv_SdlPoint2 pivot = { center->x, center->y };
    if (bytes == 1 && quadrant < 0) {
        // SDL includes padding in the indexed background only for this path.
        SDL_memset(dst->pixels, (int)(get_colorkey(src) & 0xff), (size_t)output.size);
    }
    if (!rv_sdl_rotate(input, from, output, to, bytes, rotation, pivot, flipx, flipy, smooth)) {
        return SDL_SetError("Invalid rotation geometry");
    }
    return true;
}
