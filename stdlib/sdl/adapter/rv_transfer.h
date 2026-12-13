// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#ifndef RUSTV_TRANSFER_H
#define RUSTV_TRANSFER_H

static inline RustV_View format_view(const SDL_PixelFormatDetails *fmt)
{
    const RustV_View view = { (const Uint8 *)fmt, sizeof(*fmt) };
    return view;
}

static inline rv_SdlRows rows(int w, int h, int pitch)
{
    const rv_SdlRows result = { { (Uint64)w, (Uint64)h, (Uint64)(pitch < 0 ? -(Sint64)pitch : pitch) },
                               pitch < 0 };
    return result;
}

static inline Uint64 span(rv_SdlRows r, const SDL_PixelFormatDetails *fmt)
{
    return (r.p_plane.p_height - 1) * r.p_plane.p_pitch + r.p_plane.p_width * fmt->bytes_per_pixel;
}

static inline rv_SdlBlitOrigin origin(SDL_Surface *surface, const SDL_Rect *area, const SDL_PixelFormatDetails *format)
{
    const rv_SdlRect rect = { area->x, area->y, area->w, area->h };
    return rv_sdl_blit_origin(rect, surface->w, surface->h, surface->pitch,
                              format->bits_per_pixel, format->bytes_per_pixel);
}

#endif
