// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

static RustV_Buffer RustV_SurfacePixels(SDL_Surface *surface)
{
    const RustV_Buffer pixels = { (Uint8 *)surface->pixels, (Uint64)surface->h * surface->pitch };
    return pixels;
}

static bool SDL_FlipSurfaceHorizontal(SDL_Surface *surface)
{
    if (SDL_BITSPERPIXEL(surface->format) < 8) {
        return SDL_Unsupported();
    }
    return rv_sdl_flip_horizontal(RustV_SurfacePixels(surface), surface->pitch, surface->w,
                                  SDL_BYTESPERPIXEL(surface->format));
}

static bool SDL_FlipSurfaceVertical(SDL_Surface *surface)
{
    return rv_sdl_flip_vertical(RustV_SurfacePixels(surface), surface->pitch);
}

// Borrow only the active bytes of each scanline. Source and destination
// may coincide, have different padding or advance in opposite directions.
static void RustV_Premultiply(int w, int h, const void *src, int src_stride, void *dst, int dst_stride,
                              bool high, bool floating)
{
    if (w <= 0 || h <= 0) {
        return;
    }
    const Uint64 size = (Uint64)w * (floating ? 16 : 4);
    for (int y = 0; y < h; ++y) {
        const RustV_View input = { (const Uint8 *)src + (ptrdiff_t)y * src_stride, size };
        const RustV_Buffer output = { (Uint8 *)dst + (ptrdiff_t)y * dst_stride, size };
        if (floating) {
            rv_sdl_premultiply_float_row(input, output);
        } else {
            rv_sdl_premultiply_row(input, output, high);
        }
    }
}

static void SDL_PremultiplyAlpha_AXYZ8888(int w, int h, const void *src, int sp, void *dst, int dp)
{
    RustV_Premultiply(w, h, src, sp, dst, dp, true, false);
}

static void SDL_PremultiplyAlpha_XYZA8888(int w, int h, const void *src, int sp, void *dst, int dp)
{
    RustV_Premultiply(w, h, src, sp, dst, dp, false, false);
}

static void SDL_PremultiplyAlpha_AXYZ128(int w, int h, const void *src, int sp, void *dst, int dp)
{
    RustV_Premultiply(w, h, src, sp, dst, dp, true, true);
}
