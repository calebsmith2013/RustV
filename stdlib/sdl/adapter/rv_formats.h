// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

// formats.rv constructs this record by byte offset. Reject an ABI change
// before compiling either direction of the conversion.
SDL_COMPILE_TIME_ASSERT(rv_format, sizeof(SDL_PixelFormatDetails) == 32 && sizeof(SDL_PixelFormat) == 4);
#define RV_FORMAT_OFFSET(field, pos) SDL_COMPILE_TIME_ASSERT(rv_format_##field, offsetof(SDL_PixelFormatDetails, field) == pos)
RV_FORMAT_OFFSET(format, 0);
RV_FORMAT_OFFSET(bits_per_pixel, 4);
RV_FORMAT_OFFSET(bytes_per_pixel, 5);
RV_FORMAT_OFFSET(padding, 6);
RV_FORMAT_OFFSET(Rmask, 8);
RV_FORMAT_OFFSET(Gmask, 12);
RV_FORMAT_OFFSET(Bmask, 16);
RV_FORMAT_OFFSET(Amask, 20);
RV_FORMAT_OFFSET(Rbits, 24);
RV_FORMAT_OFFSET(Gbits, 25);
RV_FORMAT_OFFSET(Bbits, 26);
RV_FORMAT_OFFSET(Abits, 27);
RV_FORMAT_OFFSET(Rshift, 28);
RV_FORMAT_OFFSET(Gshift, 29);
RV_FORMAT_OFFSET(Bshift, 30);
RV_FORMAT_OFFSET(Ashift, 31);
#undef RV_FORMAT_OFFSET

static RustV_View RustV_Format(const SDL_PixelFormatDetails *details)
{
    const RustV_View borrowed = { (const Uint8 *)details, sizeof(*details) };
    return borrowed;
}

static bool RustV_FormatSupported(SDL_PixelFormat format)
{
#ifndef SDL_HAVE_YUV
    if (SDL_ISPIXELFORMAT_FOURCC(format)) {
        return SDL_SetError("SDL not built with YUV support");
    }
#endif
    return true;
}

bool SDLCALL SDL_GetMasksForPixelFormat(SDL_PixelFormat format, int *bpp, Uint32 *r, Uint32 *g, Uint32 *b, Uint32 *a)
{
    if (!RustV_FormatSupported(format)) {
        return false;
    }
    const rv_SdlMasks masks = rv_sdl_pixel_masks(format);
    *bpp = (int)masks.p_bpp;
    *r = (Uint32)masks.p_red;
    *g = (Uint32)masks.p_green;
    *b = (Uint32)masks.p_blue;
    *a = (Uint32)masks.p_alpha;
    return masks.p_valid || SDL_SetError("Unknown pixel format");
}

SDL_PixelFormat SDLCALL SDL_GetPixelFormatForMasks(int bpp, Uint32 r, Uint32 g, Uint32 b, Uint32 a)
{
    return (SDL_PixelFormat)rv_sdl_format_for_masks((Uint32)bpp, r, g, b, a);
}

static bool SDL_InitPixelFormatDetails(SDL_PixelFormatDetails *details, SDL_PixelFormat format)
{
    if (!RustV_FormatSupported(format)) {
        return false;
    }
    const RustV_Buffer out = { (Uint8 *)details, sizeof(*details) };
    return rv_sdl_init_format(out, format, rv_sdl_pixel_masks(format)) || SDL_SetError("Unknown pixel format");
}

void SDL_Get8888AlphaMaskAndShift(const SDL_PixelFormatDetails *format, Uint32 *mask, Uint32 *shift)
{
    const rv_SdlAlpha alpha = rv_sdl_alpha8888(RustV_Format(format));
    *mask = (Uint32)alpha.p_mask;
    *shift = (Uint32)alpha.p_shift;
}

SDL_Colorspace SDL_GetDefaultColorspaceForFormat(SDL_PixelFormat format)
{
    return (SDL_Colorspace)rv_sdl_colorspace(format);
}
